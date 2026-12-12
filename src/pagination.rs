//! Walking every page of a list.

use crate::error::Error;
use crate::request::{Pagination, Request};
use serde::de::DeserializeOwned;
use std::collections::VecDeque;

/// A list answer: its rows and what it says about the rest. Implemented by the generated list responses.
pub trait Page {
    /// One row.
    type Item;
    /// The rows of this page.
    fn into_items(self) -> Vec<Self::Item>;
    /// `pagination.hasMore`, where the list reports it.
    fn has_more(&self) -> Option<bool>;
    /// `pagination.total`, where the list reports it.
    fn total(&self) -> Option<i64>;
}

/// Yields every row of a list, fetching pages as needed. Made by [`Request::paginate`].
///
/// ```no_run
/// # async fn run(client: clickambassador::Client) -> Result<(), clickambassador::Error> {
/// let mut campaigns = client.campaigns().list(Default::default()).paginate();
/// while let Some(campaign) = campaigns.next().await? {
///     println!("{}", campaign.name);
/// }
/// # Ok(()) }
/// ```
pub struct Paginator<'a, T: Page, D> {
    request: Request<'a, T, D>,
    buffer: VecDeque<T::Item>,
    /// Next `offset` (offset lists) or `page` (page lists).
    cursor: i64,
    seen: i64,
    done: bool,
}

impl<'a, T: Page + DeserializeOwned, D> Request<'a, T, D> {
    /// Every row of the list, from this request's `offset` or `page` onwards; `limit` stays the page size.
    pub fn paginate(self) -> Paginator<'a, T, D> {
        let (key, first) = match self.op.pagination {
            Pagination::Page => ("page", 1),
            _ => ("offset", 0),
        };
        let cursor = self.query_value(key).and_then(|v| v.parse().ok()).unwrap_or(first);
        Paginator {
            request: self,
            buffer: VecDeque::new(),
            cursor,
            seen: 0,
            done: false,
        }
    }
}

impl<T: Page + DeserializeOwned, D> Paginator<'_, T, D> {
    /// The next row, or `None` after the last.
    pub async fn next(&mut self) -> Result<Option<T::Item>, Error> {
        if self.buffer.is_empty() && !self.done {
            let key = if self.request.op.pagination == Pagination::Page {
                "page"
            } else {
                "offset"
            };
            let page = self.request.clone().query_param(key, self.cursor).send().await?;
            let (more, total) = (page.has_more(), page.total());
            let items = page.into_items();
            let count = items.len() as i64;
            self.seen += count;
            let paged = self.request.op.pagination == Pagination::Page;
            self.cursor += if paged { 1 } else { count };
            let position = if paged { self.seen } else { self.cursor };
            self.done = count == 0 || more == Some(false) || total.is_some_and(|t| position >= t);
            self.buffer.extend(items);
        }
        Ok(self.buffer.pop_front())
    }

    /// Every remaining row.
    pub async fn collect(mut self) -> Result<Vec<T::Item>, Error> {
        let mut all = Vec::new();
        while let Some(item) = self.next().await? {
            all.push(item);
        }
        Ok(all)
    }

    /// [`Paginator::next`] without an async runtime.
    #[cfg(feature = "blocking")]
    pub fn next_blocking(&mut self) -> Result<Option<T::Item>, Error> {
        let client = self.request.client.clone();
        client.runtime().block_on(self.next())
    }

    /// [`Paginator::collect`] without an async runtime.
    #[cfg(feature = "blocking")]
    pub fn collect_blocking(self) -> Result<Vec<T::Item>, Error> {
        let client = self.request.client.clone();
        client.runtime().block_on(self.collect())
    }
}
