//! What a turn cost: the tokens the model API reported, at the price of the model that spent
//! them. The only place prices are kept.
//!
//! Prices are Anthropic's list prices for the Claude API, in US dollars per million tokens, as
//! published on platform.claude.com/docs/en/about-claude/pricing and read on 2026-11-28. They
//! change: update this table with them. Left out because we never ask for them: fast mode,
//! US-only inference (1.1x) and batches (half price). A negotiated discount is not known here.
//!
//! Owns: `spent`, `Spent`.
//! Not allowed: IO.
use serde_json::Value as J;

/// Thousandths of a dollar per million tokens, which is billionths of a dollar per token.
#[derive(Clone, Copy, Debug)]
struct Price {
    input: u64,
    /// Writing to the cache, kept 5 minutes and kept an hour.
    write_5m: u64,
    write_1h: u64,
    read: u64,
    output: u64,
}

const fn price(input: u64, write_5m: u64, write_1h: u64, read: u64, output: u64) -> Price {
    Price {
        input,
        write_5m,
        write_1h,
        read,
        output,
    }
}

const FABLE_5_2: Price = price(8_000, 10_000, 16_000, 200, 40_000);
const FABLE_5_1: Price = price(10_000, 12_500, 20_000, 250, 50_000);
const FABLE_5: Price = price(10_000, 12_500, 20_000, 1_000, 50_000);
const OPUS: Price = price(5_000, 6_250, 10_000, 500, 25_000);
const SONNET_4: Price = price(3_000, 3_750, 6_000, 300, 15_000);
/// Haiku 5.5 costs five times as much for a prompt longer than this, the whole request over.
const HAIKU_LONG_PROMPT: u64 = 100_000;

const PRICES: &[(&str, Price)] = &[
    ("claude-fable-5-2", FABLE_5_2),
    ("claude-mythos-5-2", FABLE_5_2),
    ("claude-fable-5-1", FABLE_5_1),
    ("claude-mythos-5-1", FABLE_5_1),
    ("claude-fable-5", FABLE_5),
    ("claude-mythos-5", FABLE_5),
    ("claude-opus-5-5", price(4_000, 5_000, 8_000, 200, 20_000)),
    ("claude-opus-5", OPUS),
    ("claude-opus-4-8", OPUS),
    ("claude-opus-4-7", OPUS),
    ("claude-opus-4-6", OPUS),
    ("claude-opus-4-5", OPUS),
    ("claude-sonnet-5-5", price(2_000, 2_500, 4_000, 100, 10_000)),
    ("claude-sonnet-5", price(2_000, 2_500, 4_000, 200, 10_000)),
    ("claude-sonnet-4-6", SONNET_4),
    ("claude-sonnet-4-5", SONNET_4),
    ("claude-haiku-5-5", price(100, 125, 200, 10, 500)),
    ("claude-haiku-4-5", price(1_000, 1_250, 2_000, 100, 5_000)),
];
const HAIKU_LONG: Price = price(500, 625, 1_000, 50, 2_500);
/// What a model that is not listed is taken to cost: the most of each, so that a money limit
/// still holds.
const UNLISTED: Price = price(10_000, 12_500, 20_000, 1_000, 50_000);

/// The price of `model`, for a request whose prompt has `prompt` tokens.
fn of(model: &str, prompt: u64) -> Price {
    // A dated name (`claude-haiku-4-5-20251001`) costs what the model does.
    let name = match model.rsplit_once('-') {
        Some((name, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => model,
    };
    if name == "claude-haiku-5-5" && prompt > HAIKU_LONG_PROMPT {
        return HAIKU_LONG;
    }
    let listed = PRICES.iter().find(|(known, _)| *known == name);
    listed.map_or(UNLISTED, |(_, price)| *price)
}

/// What a reply used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spent {
    /// Fresh, written to the cache and read from it.
    pub input_tokens: i64,
    pub output_tokens: i64,
    /// Millionths of a US dollar.
    pub micro_usd: i64,
}

/// One attempt's counts, at the price of `model`.
fn attempt(usage: &J, model: &str) -> Spent {
    let count = |value: &J| value.as_u64().unwrap_or(0);
    let input = count(&usage["input_tokens"]);
    let read = count(&usage["cache_read_input_tokens"]);
    let written = count(&usage["cache_creation_input_tokens"]);
    let long = count(&usage["cache_creation"]["ephemeral_1h_input_tokens"]).min(written);
    let output = count(&usage["output_tokens"]);
    let prompt = input.saturating_add(read).saturating_add(written);
    let p = of(model, prompt);
    let billionths = [
        (input, p.input),
        (written - long, p.write_5m),
        (long, p.write_1h),
        (read, p.read),
        (output, p.output),
    ]
    .iter()
    .fold(0u64, |sum, (tokens, price)| {
        sum.saturating_add(tokens.saturating_mul(*price))
    });
    let signed = |n: u64| i64::try_from(n).unwrap_or(i64::MAX);
    Spent {
        input_tokens: signed(prompt),
        output_tokens: signed(output),
        micro_usd: signed(billionths.div_ceil(1_000)),
    }
}

/// What the `usage` of a reply comes to. `asked` is the model the request named, `answered` the
/// one that replied: when the API ran the request again on a fallback model, each attempt is
/// listed and priced as itself, the declined one too, though not every declined attempt is
/// billed.
pub fn spent(usage: &J, asked: &str, answered: &str) -> Spent {
    let answering = attempt(usage, answered);
    let Some(attempts) = usage["iterations"].as_array() else {
        return answering;
    };
    let listed = attempts.iter().fold(Spent::default(), |sum, one| {
        let spent = match one["model"].as_str() {
            Some(model) => attempt(one, model),
            // Not said: the dearer of the two it can be.
            None => {
                let (a, b) = (attempt(one, asked), attempt(one, answered));
                if a.micro_usd > b.micro_usd { a } else { b }
            }
        };
        Spent {
            input_tokens: sum.input_tokens.saturating_add(spent.input_tokens),
            output_tokens: sum.output_tokens.saturating_add(spent.output_tokens),
            micro_usd: sum.micro_usd.saturating_add(spent.micro_usd),
        }
    });
    // The attempts include the one answering: whichever says more is counted.
    Spent {
        input_tokens: listed.input_tokens.max(answering.input_tokens),
        output_tokens: listed.output_tokens.max(answering.output_tokens),
        micro_usd: listed.micro_usd.max(answering.micro_usd),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MILLION: u64 = 1_000_000;

    #[test]
    fn each_kind_of_token_has_its_price() {
        let usage = json!({
            "input_tokens": MILLION,
            "cache_creation_input_tokens": 2 * MILLION,
            "cache_creation": {
                "ephemeral_5m_input_tokens": MILLION,
                "ephemeral_1h_input_tokens": MILLION
            },
            "cache_read_input_tokens": MILLION,
            "output_tokens": MILLION,
        });
        let spent = spent(&usage, "claude-opus-5-5", "claude-opus-5-5");
        // $4 + $5 + $8 + $0.20 + $20.
        assert_eq!(spent.micro_usd, 37_200_000);
        assert_eq!(spent.input_tokens, 4_000_000);
        assert_eq!(spent.output_tokens, 1_000_000);
    }

    #[test]
    fn a_name_is_priced_exactly_and_an_unknown_one_as_the_dearest() {
        let usage = json!({ "input_tokens": MILLION, "output_tokens": 0 });
        let dollars = |model: &str| spent(&usage, model, model).micro_usd / 1_000_000;
        assert_eq!(dollars("claude-opus-5-5"), 4);
        assert_eq!(dollars("claude-opus-5"), 5);
        assert_eq!(dollars("claude-sonnet-4-6"), 3);
        assert_eq!(dollars("claude-haiku-4-5-20251001"), 1);
        // Not a name that starts like a listed one.
        assert_eq!(dollars("claude-opus-5-9"), 10);
        assert_eq!(dollars(""), 10);
    }

    #[test]
    fn a_long_prompt_costs_haiku_more() {
        let cost = |input: u64| {
            let usage = json!({ "input_tokens": input, "output_tokens": 0 });
            spent(&usage, "claude-haiku-5-5", "claude-haiku-5-5").micro_usd
        };
        assert_eq!(cost(100_000), 10_000);
        assert_eq!(cost(100_001), 50_001);
    }

    #[test]
    fn a_fraction_of_a_millionth_counts_as_one() {
        let usage = json!({ "input_tokens": 1, "output_tokens": 0 });
        assert_eq!(
            spent(&usage, "claude-haiku-5-5", "claude-haiku-5-5").micro_usd,
            1
        );
    }

    #[test]
    fn a_fallback_is_priced_attempt_by_attempt() {
        let usage = json!({
            "input_tokens": 1000, "output_tokens": 100,
            "iterations": [
                { "type": "message", "model": "claude-opus-5-5",
                  "input_tokens": 1000, "output_tokens": 0 },
                { "type": "fallback_message", "model": "claude-opus-5",
                  "input_tokens": 1000, "output_tokens": 100 }
            ]
        });
        let spent = spent(&usage, "claude-opus-5-5", "claude-opus-5");
        // 1000 × $4, then 1000 × $5 + 100 × $25, per million.
        assert_eq!(spent.micro_usd, 4_000 + 5_000 + 2_500);
        assert_eq!((spent.input_tokens, spent.output_tokens), (2000, 100));
        // No model named: the dearer.
        let unnamed = json!({
            "input_tokens": 0, "output_tokens": 0,
            "iterations": [{ "input_tokens": 1000, "output_tokens": 0 }]
        });
        assert_eq!(
            super::spent(&unnamed, "claude-opus-5-5", "claude-opus-5").micro_usd,
            5_000
        );
    }
}
