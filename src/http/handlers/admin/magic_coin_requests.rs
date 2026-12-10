use std::collections::{HashMap, HashSet};

use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{
    Cart, CartItem, CartStatus, MagicCoinBalance, MagicCoinRequest, MagicCoinRequestBlock, MagicCoinRequestPolicy,
    MagicCoinRequestStatus, Order, OrderStatus, User,
};

/// How many decided requests the history shows.
const HISTORY_LIMIT: u64 = 100;

/// One refill request with the signals an administrator judges it by.
#[derive(Serialize)]
pub struct RequestRow {
    id: i64,
    status: MagicCoinRequestStatus,
    granted_coins: Option<i32>,
    blocked_user: bool,
    created_at: Timestamp,
    decided_at: Option<Timestamp>,
    decided_by_email: Option<String>,
    user_id: i64,
    user_email: String,
    user_name: Option<String>,
    account_created_at: Timestamp,
    current_balance: i32,
    paid_order_count: usize,
    active_cart_item_count: i64,
    coins_first_spent_at: Option<Timestamp>,
    coins_last_updated_at: Option<Timestamp>,
    total_request_count: usize,
    total_approved_coins: i64,
    is_currently_blocked: bool,
}

#[derive(Serialize)]
pub struct BlockRow {
    id: i64,
    user_id: i64,
    user_email: String,
    user_name: Option<String>,
    account_created_at: Timestamp,
    current_balance: i32,
    paid_order_count: usize,
    blocked_at: Timestamp,
    blocked_by_email: Option<String>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    user.authorize(MagicCoinRequestPolicy::manage, ()).await?;

    let pending = MagicCoinRequest::query()
        .with((MagicCoinRequest::user, MagicCoinRequest::decided_by))
        .filter(MagicCoinRequest::status.eq(MagicCoinRequestStatus::Pending))
        .order_by(MagicCoinRequest::created_at.desc())
        .order_by(MagicCoinRequest::id.desc())
        .get()
        .await?;
    let decided = MagicCoinRequest::query()
        .with((MagicCoinRequest::user, MagicCoinRequest::decided_by))
        .filter(MagicCoinRequest::status.ne(MagicCoinRequestStatus::Pending))
        .order_by(MagicCoinRequest::decided_at.desc())
        .order_by(MagicCoinRequest::id.desc())
        .limit(HISTORY_LIMIT)
        .get()
        .await?;
    let blocks = MagicCoinRequestBlock::query()
        .with((MagicCoinRequestBlock::user, MagicCoinRequestBlock::blocked_by))
        .order_by(MagicCoinRequestBlock::created_at.desc())
        .order_by(MagicCoinRequestBlock::id.desc())
        .get()
        .await?;
    let user_ids = pending
        .iter()
        .chain(&decided)
        .map(|request| request.user_id)
        .chain(blocks.iter().map(|block| block.user_id));
    let signals = Signals::of(user_ids.collect()).await?;

    head::merge(Head::new().title("Magic Coins"));

    Ok(inertia::render(
        "Admin/MagicCoins/Index",
        props! {
            pending_requests => signals.requests(pending),
            decided_requests => signals.requests(decided),
            blocks => signals.blocks(blocks),
        },
    ))
}

/// What the stored data says about each requester, fetched once for every row of the page.
struct Signals {
    balances: HashMap<i64, MagicCoinBalance>,
    requests: HashMap<i64, (usize, i64)>,
    blocked: HashSet<i64>,
    paid_orders: HashMap<i64, usize>,
    cart_items: HashMap<i64, i64>,
}

impl Signals {
    async fn of(user_ids: HashSet<i64>) -> laravel::Result<Self> {
        let balances = MagicCoinBalance::query()
            .filter(MagicCoinBalance::user_id.is_in(&user_ids))
            .get()
            .await?
            .into_iter()
            .filter_map(|balance| Some((balance.user_id?, balance)))
            .collect();
        let mut requests = HashMap::new();
        for request in MagicCoinRequest::query()
            .filter(MagicCoinRequest::user_id.is_in(&user_ids))
            .get()
            .await?
        {
            let (count, coins) = requests.entry(request.user_id).or_insert((0, 0));
            *count += 1;
            *coins += i64::from(request.granted_coins.unwrap_or(0));
        }
        let blocked = MagicCoinRequestBlock::query()
            .filter(MagicCoinRequestBlock::user_id.is_in(&user_ids))
            .pluck(MagicCoinRequestBlock::user_id)
            .await?
            .into_iter()
            .collect();
        let mut paid_orders = HashMap::new();
        for user_id in Order::query()
            .filter(Order::user_id.is_in(&user_ids) & Order::status.eq(OrderStatus::Paid))
            .pluck(Order::user_id)
            .await?
            .into_iter()
            .flatten()
        {
            *paid_orders.entry(user_id).or_insert(0) += 1;
        }
        let cart_items = Cart::query()
            .filter(Cart::user_id.is_in(&user_ids) & Cart::status.eq(CartStatus::Active))
            .with_sum(Cart::cart_items, CartItem::quantity)
            .get()
            .await?
            .into_iter()
            .filter_map(|cart| Some((cart.user_id?, cart.cart_items.sum(CartItem::quantity))))
            .collect();

        Ok(Self {
            balances,
            requests,
            blocked,
            paid_orders,
            cart_items,
        })
    }

    fn requests(&self, requests: Vec<MagicCoinRequest>) -> Vec<RequestRow> {
        requests
            .into_iter()
            .map(|request| {
                let balance = self.balances.get(&request.user_id);
                let (total_request_count, total_approved_coins) =
                    self.requests.get(&request.user_id).copied().unwrap_or((1, 0));
                RequestRow {
                    id: request.id,
                    status: request.status,
                    granted_coins: request.granted_coins,
                    blocked_user: request.blocked_user,
                    created_at: request.created_at,
                    decided_at: request.decided_at,
                    decided_by_email: request.decided_by.as_ref().map(|admin| admin.email.clone()),
                    user_id: request.user_id,
                    user_email: request.user.email.clone(),
                    user_name: full_name(&request.user),
                    account_created_at: request.user.created_at,
                    current_balance: balance.map_or(MagicCoinBalance::INITIAL, |balance| balance.balance),
                    paid_order_count: self.paid_order_count(request.user_id),
                    active_cart_item_count: self.cart_items.get(&request.user_id).copied().unwrap_or(0),
                    coins_first_spent_at: balance.map(|balance| balance.created_at),
                    coins_last_updated_at: balance.map(|balance| balance.updated_at),
                    total_request_count,
                    total_approved_coins,
                    is_currently_blocked: self.blocked.contains(&request.user_id),
                }
            })
            .collect()
    }

    fn blocks(&self, blocks: Vec<MagicCoinRequestBlock>) -> Vec<BlockRow> {
        blocks
            .into_iter()
            .map(|block| BlockRow {
                id: block.id,
                user_id: block.user_id,
                user_email: block.user.email.clone(),
                user_name: full_name(&block.user),
                account_created_at: block.user.created_at,
                current_balance: self
                    .balances
                    .get(&block.user_id)
                    .map_or(MagicCoinBalance::INITIAL, |balance| balance.balance),
                paid_order_count: self.paid_order_count(block.user_id),
                blocked_at: block.created_at,
                blocked_by_email: block.blocked_by.as_ref().map(|admin| admin.email.clone()),
            })
            .collect()
    }

    fn paid_order_count(&self, user_id: i64) -> usize {
        self.paid_orders.get(&user_id).copied().unwrap_or(0)
    }
}

fn full_name(user: &User) -> Option<String> {
    user.shipping_address.as_ref()?.full_name()
}
