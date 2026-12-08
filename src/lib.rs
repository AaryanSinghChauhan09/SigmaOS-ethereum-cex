#![forbid(unsafe_code)]
//! SigmaOS-ethereum-cex — exchange order-book math & pair handling.
//!
//! Normalizes trading pairs (ETH/USDT, WETH-USDC), computes
//! spread/mid-price/depth from order-book levels, and
//! validates price/amount inputs. Pure math — no network.

/// A price level: price + total size at that level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub price: f64,
    pub size: f64,
}

/// An order book side (bids or asks), sorted best-first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BookSide {
    pub levels: Vec<Level>,
}

impl BookSide {
    /// Best bid = highest price; best ask = lowest price.
    pub fn best(&self, is_bid: bool) -> Option<f64> {
        if self.levels.is_empty() {
            return None;
        }
        if is_bid {
            Some(
                self.levels
                    .iter()
                    .map(|l| l.price)
                    .fold(f64::NEG_INFINITY, f64::max),
            )
        } else {
            Some(
                self.levels
                    .iter()
                    .map(|l| l.price)
                    .fold(f64::INFINITY, f64::min),
            )
        }
    }
    /// Total size within `depth` fraction of best price.
    pub fn depth_near(&self, is_bid: bool, frac: f64) -> f64 {
        let Some(best) = self.best(is_bid) else {
            return 0.0;
        };
        self.levels
            .iter()
            .filter(|l| {
                if is_bid {
                    l.price >= best * (1.0 - frac)
                } else {
                    l.price <= best * (1.0 + frac)
                }
            })
            .map(|l| l.size)
            .sum()
    }
}

/// Spread between best bid and best ask.
pub fn spread(bid: f64, ask: f64) -> f64 {
    ask - bid
}
/// Mid price.
pub fn mid(bid: f64, ask: f64) -> f64 {
    (bid + ask) / 2.0
}
/// Spread in basis points relative to mid.
pub fn spread_bps(bid: f64, ask: f64) -> f64 {
    let m = mid(bid, ask);
    if m == 0.0 {
        return 0.0;
    }
    spread(bid, ask) / m * 10_000.0
}

/// Slippage for a market order of `size` walking `side` levels.
/// Returns (avg_price, filled). Walks levels best→worst.
pub fn market_buy_avg(levels: &[Level], size: f64) -> Option<(f64, f64)> {
    // asks sorted ascending by price
    let mut sorted: Vec<Level> = levels.to_vec();
    sorted.sort_by(|a, b| a.price.partial_cmp(&b.price).unwrap());
    let mut remaining = size;
    let mut cost = 0.0;
    let mut filled = 0.0;
    for l in &sorted {
        if remaining <= 0.0 {
            break;
        }
        let take = remaining.min(l.size);
        cost += take * l.price;
        filled += take;
        remaining -= take;
    }
    if filled > 0.0 {
        Some((cost / filled, filled))
    } else {
        None
    }
}

/// Market sell (walk bids descending).
pub fn market_sell_avg(levels: &[Level], size: f64) -> Option<(f64, f64)> {
    let mut sorted: Vec<Level> = levels.to_vec();
    sorted.sort_by(|a, b| b.price.partial_cmp(&a.price).unwrap());
    let mut remaining = size;
    let mut proceeds = 0.0;
    let mut filled = 0.0;
    for l in &sorted {
        if remaining <= 0.0 {
            break;
        }
        let take = remaining.min(l.size);
        proceeds += take * l.price;
        filled += take;
        remaining -= take;
    }
    if filled > 0.0 {
        Some((proceeds / filled, filled))
    } else {
        None
    }
}

/// Normalize a pair string: "ETH/USDT", "eth-usdt", "ETHUSDT" → (base, quote).
pub fn normalize_pair(s: &str) -> Option<(String, String)> {
    let t = s.trim().to_uppercase();
    for sep in ['/', '-', '_', ':'] {
        if let Some((b, q)) = t.split_once(sep) {
            if !b.is_empty() && !q.is_empty() {
                return Some((b.to_string(), q.to_string()));
            }
        }
    }
    // concatenated known bases
    for base in [
        "ETH", "WETH", "BTC", "USDT", "USDC", "DAI", "WBTC", "STETH", "LINK", "UNI",
    ] {
        if let Some(q) = t.strip_prefix(base) {
            if !q.is_empty() {
                return Some((base.to_string(), q.to_string()));
            }
        }
    }
    None
}

/// Validate a positive finite price/amount.
pub fn valid_amount(v: f64) -> bool {
    v.is_finite() && v > 0.0
}
pub fn valid_price(v: f64) -> bool {
    v.is_finite() && v > 0.0 && v < 1e12
}

/// Round to exchange tick size (e.g. tick=0.01 → 2 decimals).
pub fn round_tick(v: f64, tick: f64) -> f64 {
    if tick <= 0.0 {
        return v;
    }
    (v / tick).round() * tick
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_normalize() {
        assert_eq!(
            normalize_pair("eth/usdt"),
            Some(("ETH".into(), "USDT".into()))
        );
        assert_eq!(
            normalize_pair("ETH-USDC"),
            Some(("ETH".into(), "USDC".into()))
        );
        assert_eq!(
            normalize_pair("ETHUSDT"),
            Some(("ETH".into(), "USDT".into()))
        );
        assert_eq!(
            normalize_pair("WETH/DAI"),
            Some(("WETH".into(), "DAI".into()))
        );
        assert_eq!(normalize_pair(""), None);
    }

    #[test]
    fn spread_math() {
        assert!((mid(100.0, 102.0) - 101.0).abs() < 1e-9);
        assert!((spread_bps(100.0, 101.0) - 99.5).abs() < 0.1);
    }

    #[test]
    fn market_walk() {
        let asks = vec![
            Level {
                price: 100.0,
                size: 1.0,
            },
            Level {
                price: 101.0,
                size: 2.0,
            },
        ];
        // buy 2.0: 1@100 + 1@101 → avg 100.5
        let (avg, filled) = market_buy_avg(&asks, 2.0).unwrap();
        assert!((avg - 100.5).abs() < 1e-9);
        assert!((filled - 2.0).abs() < 1e-9);
    }

    #[test]
    fn depth_near() {
        let side = BookSide {
            levels: vec![
                Level {
                    price: 100.0,
                    size: 5.0,
                },
                Level {
                    price: 99.0,
                    size: 3.0,
                },
                Level {
                    price: 90.0,
                    size: 10.0,
                },
            ],
        };
        // within 1% of best(100): only 100-level → 5
        assert_eq!(side.depth_near(true, 0.005), 5.0);
    }

    #[test]
    fn tick_round() {
        assert!((round_tick(100.456, 0.01) - 100.46).abs() < 1e-9);
    }
}
