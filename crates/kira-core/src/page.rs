//! Pagination shared by every list that can grow without limit.
//!
//! Each list has its own cursor type `C`, because each is ordered differently.

use serde::{Deserialize, Serialize};

/// Largest page any list returns, so memory use stays bounded.
pub const MAX_PAGE: u32 = 200;

/// Page size to use for a requested one. Zero means [`MAX_PAGE`].
pub fn page_size(requested: u32) -> u32 {
    match requested {
        0 => MAX_PAGE,
        size => size.min(MAX_PAGE),
    }
}

/// Part of a list, and where it continues.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct Page<T, C> {
    /// The items of this page.
    pub items: Vec<T>,
    /// Pass it back to get the following page. `None` on the last one.
    pub next: Option<C>,
}

impl<T, C> Page<T, C> {
    /// Builds a page from up to `size + 1` items: the extra one only tells
    /// whether more follow, which avoids a final request that returns nothing.
    /// `cursor` receives the last item kept.
    pub fn from_overfetch(mut items: Vec<T>, size: u32, cursor: impl FnOnce(&T) -> C) -> Self {
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        let has_more = items.len() > size;
        items.truncate(size);
        let next = if has_more {
            items.last().map(cursor)
        } else {
            None
        };
        Self { items, next }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_to_the_next_page_only_when_there_is_one() {
        let more = Page::from_overfetch(vec![1, 2, 3], 2, |last| *last);
        assert_eq!(more.items, [1, 2]);
        assert_eq!(more.next, Some(2));

        let last = Page::from_overfetch(vec![1, 2], 2, |last| *last);
        assert_eq!(last.items, [1, 2]);
        assert_eq!(last.next, None);
    }

    #[test]
    fn bounds_the_page_size() {
        assert_eq!(page_size(0), MAX_PAGE);
        assert_eq!(page_size(10), 10);
        assert_eq!(page_size(u32::MAX), MAX_PAGE);
    }
}
