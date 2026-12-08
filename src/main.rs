#![forbid(unsafe_code)]
use ethereum_cex::*;

fn main() {
    // demo book
    let asks = vec![
        Level {
            price: 3450.25,
            size: 1.5,
        },
        Level {
            price: 3451.00,
            size: 3.0,
        },
        Level {
            price: 3455.50,
            size: 0.8,
        },
    ];
    let bids = [
        Level {
            price: 3450.00,
            size: 2.0,
        },
        Level {
            price: 3449.50,
            size: 4.0,
        },
    ];
    let best_ask = asks.iter().map(|l| l.price).fold(f64::INFINITY, f64::min);
    let best_bid = bids
        .iter()
        .map(|l| l.price)
        .fold(f64::NEG_INFINITY, f64::max);
    println!("ETH/USDT demo book:");
    println!(
        "  best bid {:.2} / ask {:.2}  spread {:.4} ({:.1} bps)  mid {:.2}",
        best_bid,
        best_ask,
        spread(best_bid, best_ask),
        spread_bps(best_bid, best_ask),
        mid(best_bid, best_ask)
    );
    for size in [0.5, 2.0, 5.0] {
        if let Some((avg, filled)) = market_buy_avg(&asks, size) {
            println!("  buy {size}: avg={avg:.2} filled={filled}");
        }
    }
    for p in ["eth/usdt", "ETH-USDC", "ETHUSDT", "weth/dai"] {
        println!("  pair {p} -> {:?}", normalize_pair(p));
    }
}
