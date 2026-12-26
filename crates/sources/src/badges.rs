//! Self-contained SVG data URIs for status badges.
//!
//! Baked into the binary so the overlay never makes network requests for
//! status icons. The frontend renders these via `<img src="data:...">`
//! without any JS changes — `BadgeInfo.icon_url` just carries the data URI.
//!
//! To add a new badge: create an SVG (16x16 viewBox), URL-encode
//! `<` -> `%3C`, `>` -> `%3E`, `#` -> `%23`, prefix with
//! `data:image/svg+xml;utf8,`.

/// Channel owner / broadcaster.
pub const ICON_OWNER: &str =
    "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath fill='%23FFD700' d='M2 12h12l1-8-4 3-3-5-3 5-4-3z'/%3E%3C/svg%3E";

/// Channel / chat moderator.
pub const ICON_MODERATOR: &str =
    "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath fill='%234CAF50' d='M8 1L2 3v5c0 3.5 2.5 6.5 6 7 3.5-.5 6-3.5 6-7V3z'/%3E%3Cpath fill='%23fff' d='M7 10L4.5 7.5l1-1L7 8l3.5-3.5 1 1z'/%3E%3C/svg%3E";

/// Verified streamer / user.
pub const ICON_VERIFIED: &str =
    "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Ccircle cx='8' cy='8' r='7' fill='%232196F3'/%3E%3Cpath fill='%23fff' d='M6.5 10.5l-2-2 1-1 1 1 3-3 1 1z'/%3E%3C/svg%3E";

/// Subscriber / VIP.
pub const ICON_SUBSCRIBER: &str =
    "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath fill='%23E91E63' d='M8 1.5l2 4.2 4.6.6-3.3 3.2.8 4.6L8 11.9l-4.1 2.2.8-4.6L1.4 6.3 6 5.7z'/%3E%3C/svg%3E";

/// Twitch VIP (channel VIP).
pub const ICON_VIP_TWITCH: &str =
    "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath fill='%239146FF' d='M8 1l6 7-6 7-6-7z'/%3E%3C/svg%3E";

/// VK VIP.
pub const ICON_VIP_VK: &str =
    "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath fill='%230077FF' d='M8 1l6 7-6 7-6-7z'/%3E%3C/svg%3E";

/// YouTube VIP (member).
pub const ICON_VIP_YOUTUBE: &str =
    "data:image/svg+xml;utf8,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E%3Cpath fill='%23FF0000' d='M8 1l6 7-6 7-6-7z'/%3E%3C/svg%3E";