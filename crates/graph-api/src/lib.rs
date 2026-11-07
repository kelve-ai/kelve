//! kelve's hosted service's API. Version 2 (`v2`) is what kelve uses: signing
//! in, the account and its page, scores and verified runs. Of version 1, the
//! shared graph's, kelve sends only the weekly count (`Counts`,
//! `client::Client::send_counts`), to `/v1/counts`, until version 2 has
//! somewhere for it. Here too are what both versions share: errors as RFC 9457
//! problem details, the code a browser comes back with as someone signs in,
//! and its PKCE challenge.

pub mod client;
#[cfg(feature = "stand-in")]
pub mod stand_in;
pub mod v2;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A week of how one kelve was used, as numbers only, which its person chose to
/// share. It says nothing about who sent it, or what they opened, read or
/// wrote. Its one ID is the install's, random, made when its person said yes
/// and gone when they stop: never sent with the graph's key or reading tokens,
/// so the graph can't tie it to an account.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    /// The Monday the week began: `2026-10-12`.
    pub week: String,
    /// The install's ID: 32 hex characters, 128 random bits.
    pub install: String,
    /// What sent it, and its version: `kelve/0.1.0`.
    pub agent: String,
    /// kelve's version: `0.1.0`.
    pub version: String,
    /// `macos`, `windows` or `linux`.
    pub platform: String,
    /// Whole weeks since this kelve was first used: 0 in its first week.
    pub weeks_in: u32,
    /// Days in the week it was used.
    pub days: u8,
    /// Days on which three or more links were followed.
    pub deep_days: u8,
    /// Whether it adds to the shared graph.
    pub contributing: bool,
    /// Each count, by what it counts: `opened.change`, `links.followed`,
    /// `links.written`, `entries.read`, `notes.agent`, and so on.
    pub counts: BTreeMap<String, u32>,
    /// The same counts, a day at a time: each day with any use, as
    /// `2026-10-13`, the person's own date.
    #[serde(default)]
    pub by_day: BTreeMap<String, BTreeMap<String, u32>>,
}

/// An error, as RFC 9457 problem details.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: String,
    pub status: u16,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// What a person's kelve sends to sign in, once the graph has sent their
/// browser back to it: the one-time code it came with, the PKCE verifier
/// only this kelve holds, and the address the code was sent to.
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInCode {
    pub code: String,
    pub code_verifier: String,
    pub redirect_uri: String,
}

impl std::fmt::Debug for SignInCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignInCode")
            .field("redirect_uri", &self.redirect_uri)
            .finish_non_exhaustive()
    }
}

/// The S256 PKCE challenge for a verifier (RFC 7636): the verifier's
/// SHA-256, in base64url without padding.
pub fn pkce_challenge(verifier: &str) -> String {
    use base64::Engine;
    use sha2::Digest;
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(sha2::Sha256::digest(verifier.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenges_are_as_the_rfc_writes_them() {
        // RFC 7636, appendix B.
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
