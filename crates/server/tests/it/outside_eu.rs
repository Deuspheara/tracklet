//! Who sells to a buyer outside the EU: what the payment provider is asked for.
use super::credits::{browser, shop, status, web};
use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn stripe_sells_only_the_plan_of_a_buyer_outside_the_eu(pool: PgPool) {
    // What is set here, what is bought, from where; who sells.
    let cases = [
        (Some("price_out"), "plan", true, Some(true)),
        (Some("price_out"), "plan", false, Some(false)),
        (Some("price_out"), "credits", true, Some(false)),
        (None, "plan", true, None),
        (None, "plan", false, None),
    ];
    for (i, (price, product, outside_eu, stripe_sells)) in cases.into_iter().enumerate() {
        let (srv, forms) = shop(pool.clone(), price).await;
        let (_, cookie) = browser(&srv, &format!("buyer{i}@example.test")).await;
        let said = status(&srv, &cookie).await;
        assert_eq!(said["sells_outside_eu"], price.is_some());
        let buy = Some(json!({ "product": product, "outside_eu": outside_eu }));
        let (s, j) = web(&srv, Method::POST, "/billing/checkout", &cookie, buy).await;
        assert_eq!(s, 200, "{j}");
        let form = forms.lock().unwrap()[0].1.clone();
        let sold = stripe_sells == Some(true);
        match stripe_sells {
            Some(sells) => {
                let said = format!("managed_payments%5Benabled%5D={sells}");
                assert!(form.contains(&said), "{i}: {form}");
                assert!(form.contains("stripe-version=2025-03-31.basil"), "{form}");
            }
            // As before there was such a thing.
            None => {
                assert!(!form.contains("managed_payments"), "{i}: {form}");
                assert!(!form.contains("stripe-version"), "{i}: {form}");
            }
        }
        assert_eq!(form.contains("payment_method_types"), !sold, "{i}: {form}");
        assert_eq!(
            form.contains("line_items%5B0%5D%5Bprice%5D=price_out"),
            sold,
            "{i}: {form}"
        );
        // Refused by Stripe on a page it sells on.
        for part in ["automatic_tax", "tax_id_collection", "customer_update"] {
            assert!(!form.contains(part), "{i}: {form}");
        }
    }
}
