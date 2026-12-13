//! Who sells to a buyer outside the EU: what the payment provider is asked for.
use super::credits::{browser, event, invoice, news, now, shop, status, web};
use reqwest::Method;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn stripe_sells_what_a_person_outside_the_eu_buys_for_themselves(pool: PgPool) {
    // What is set here, what is bought, from where; who sells.
    let cases = [
        (Some("price_out"), "plan", true, Some(true)),
        (Some("price_out"), "plan", false, Some(false)),
        (Some("price_out"), "credits", true, Some(true)),
        (Some("price_out"), "credits", false, Some(false)),
        (None, "plan", true, None),
        (None, "credits", true, None),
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
        let asked = match product {
            "plan" => "line_items%5B0%5D%5Bprice%5D=price_out&",
            _ => "line_items%5B0%5D%5Bprice%5D=price_out_pack&",
        };
        assert_eq!(form.contains(asked), sold, "{i}: {form}");
        // Kept on the subscription, so that the screen can say tax is added.
        let marked = form.contains("metadata%5D%5Boutside_eu%5D=true");
        assert_eq!(marked, sold && product == "plan", "{i}: {form}");
        // Refused by Stripe on a page it sells on.
        for part in ["automatic_tax", "tax_id_collection", "customer_update"] {
            assert!(!form.contains(part), "{i}: {form}");
        }
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_plan_bought_outside_the_eu_is_said_to_have_tax_added(pool: PgPool) {
    let (srv, _) = shop(pool.clone(), Some("price_out")).await;
    for (i, outside) in [true, false].into_iter().enumerate() {
        let (account, cookie) = browser(&srv, &format!("member{i}@example.test")).await;
        assert_eq!(status(&srv, &cookie).await["plan_taxed"], false);
        let mut metadata = json!({ "account_id": account });
        if outside {
            metadata["outside_eu"] = "true".into();
        }
        let mut sub = json!({
            "id": format!("sub_{i}"),
            "customer": format!("cus_{i}"),
            "status": "active",
            "metadata": metadata,
            "items": { "data": [{ "price": { "unit_amount": 900, "currency": "eur" } }] },
        });
        let kind = "customer.subscription.created";
        let started = news(&format!("evt_on{i}"), kind, now(), sub.clone());
        assert_eq!(event(&srv, "whsec_x", &started).await, 200);
        // The plan starts once the month is paid.
        let mut paid = invoice(account, &format!("sub_{i}"), &format!("in_{i}"), now());
        paid["customer"] = format!("cus_{i}").into();
        let paid = news(&format!("evt_paid{i}"), "invoice.paid", now(), paid);
        assert_eq!(event(&srv, "whsec_x", &paid).await, 200);
        let said = status(&srv, &cookie).await;
        assert_eq!(
            (&said["plan"], &said["plan_taxed"]),
            (&json!(true), &json!(outside))
        );
        // Once it is over, there is no price to say anything of.
        sub["status"] = "canceled".into();
        let kind = "customer.subscription.deleted";
        let over = news(&format!("evt_off{i}"), kind, now() + 1, sub);
        assert_eq!(event(&srv, "whsec_x", &over).await, 200);
        assert_eq!(status(&srv, &cookie).await["plan_taxed"], false);
    }
}
