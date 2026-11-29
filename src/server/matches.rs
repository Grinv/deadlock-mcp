//! The match tools: summary, one player in a match, lanes, damage and distances between players.

use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{DeadlockServer, input_schema, parse, run};
use crate::tools::{combat, matches};

#[derive(Deserialize, JsonSchema, garde::Validate)]
#[serde(deny_unknown_fields)]
pub struct MatchArgs {
    /// The match id, e.g. from `player_overview`.
    #[garde(range(min = 1))]
    pub match_id: u64,
}

#[derive(Deserialize, JsonSchema, garde::Validate)]
#[serde(deny_unknown_fields)]
pub struct MatchPlayerArgs {
    /// The match id, e.g. from `player_overview`.
    #[garde(range(min = 1))]
    pub match_id: u64,
    /// The account id (Steam32 id) of a player in that match.
    #[garde(range(min = 1))]
    pub account_id: u32,
}

#[derive(Deserialize, JsonSchema, garde::Validate)]
#[serde(deny_unknown_fields)]
pub struct MatchDamageArgs {
    /// The match id, e.g. from `player_overview`.
    #[garde(range(min = 1))]
    pub match_id: u64,
    /// The account id (Steam32 id) of a player in that match.
    #[garde(range(min = 1))]
    pub account_id: u32,
    /// Count only up to this minute of game time (15 = the laning phase); the match end when left
    /// out. The game samples damage every 3 minutes, so it is rounded down to a sample (14 gives
    /// 12:00); the answer's `until` says which.
    #[garde(inner(range(min = 1)))]
    pub until_minute: Option<u32>,
}

#[derive(Deserialize, JsonSchema, garde::Validate)]
#[serde(deny_unknown_fields)]
pub struct MatchDistanceArgs {
    /// The match id, e.g. from `player_overview`.
    #[garde(range(min = 1))]
    pub match_id: u64,
    /// The account id (Steam32 id) of a player in that match.
    #[garde(range(min = 1))]
    pub account_id: u32,
    /// The window's start, in minutes of game time.
    #[serde(default)]
    #[garde(skip)]
    pub from_minute: u32,
    /// The window's end, in minutes of game time (15 = the laning phase); the match end when left
    /// out.
    #[garde(inner(range(min = 1)))]
    pub until_minute: Option<u32>,
}

#[tool_router(router = match_tools, vis = "pub(super)")]
impl DeadlockServer {
    /// A match's mode, length, winner, objectives destroyed and Midboss kills, and every player's hero,
    /// lane, K/D/A, souls, damage and own result. A team that claims the Midboss's Rejuvenator holds
    /// one revive per crystal it claimed (at most 3) for `rejuvenator_s` seconds: a player of it who
    /// dies comes back where they died a few seconds later, each at most once, so the team can lose a
    /// fight without deaths. `killed_by` or `claimed_by` null means the match doesn't say.
    #[tool(
        title = "Match summary",
        input_schema = input_schema::<MatchArgs>(),
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn match_summary(
        &self,
        Parameters(raw): Parameters<rmcp::model::JsonObject>,
    ) -> Result<Json<matches::Summary>, CallToolResult> {
        let args: MatchArgs = parse(raw)?;
        run(move || matches::summary(args.match_id)).await
    }

    /// One player's match in depth: result and why, net worth over time, souls by source, unspent
    /// souls, deaths with killers, positions and the nearest objective, the build selected, purchases,
    /// ability upgrades and permanent buffs. `unspent.rank_in_match` counts leavers, whose souls pile
    /// up while away (`leavers_above`). `hero_build_id: null` usually means the API hasn't
    /// analysed the match's replay, not that the player had no build: ask. Read assists against
    /// `kill_participation`: few assists in a team with few kills is not staying out of fights.
    /// `awards` holds only the stats the game picked for this player; a missing one is not zero.
    #[tool(
        title = "Player in a match",
        input_schema = input_schema::<MatchPlayerArgs>(),
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn match_player(
        &self,
        Parameters(raw): Parameters<rmcp::model::JsonObject>,
    ) -> Result<Json<matches::PlayerReport>, CallToolResult> {
        let args: MatchPlayerArgs = parse(raw)?;
        run(move || matches::player(args.match_id, args.account_id)).await
    }

    /// The three lanes of a match: who laned against whom and the soul lead every 3 minutes up to
    /// 15:00. `soul_lead` is the first team's duo minus the second's: positive means the first team in
    /// `teams` is ahead.
    #[tool(
        title = "Match lanes",
        input_schema = input_schema::<MatchArgs>(),
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn match_lanes(
        &self,
        Parameters(raw): Parameters<rmcp::model::JsonObject>,
    ) -> Result<Json<matches::MatchLanes>, CallToolResult> {
        let args: MatchArgs = parse(raw)?;
        run(move || matches::lanes(args.match_id)).await
    }

    /// Who damaged a player and whom they damaged, with what, and who finished them: per hero and for
    /// the non-heroes together, damage both ways by ability, weapon and item, killing damage and
    /// seconds of crowd control received. `killing_damage` is their damage in the ~40 s before each
    /// time the player's health reached 0, Rejuvenator revives included. `damage_received` counts
    /// heroes only; `non_heroes` holds troopers, neutrals, objectives, the Midboss and summons in one.
    #[tool(
        title = "Damage in a match",
        input_schema = input_schema::<MatchDamageArgs>(),
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn match_damage(
        &self,
        Parameters(raw): Parameters<rmcp::model::JsonObject>,
    ) -> Result<Json<combat::DamageReport>, CallToolResult> {
        let args: MatchDamageArgs = parse(raw)?;
        run(move || combat::damage(args.match_id, args.account_id, args.until_minute)).await
    }

    /// How close a player stood to each other player: seconds within 10 to 60 m of each hero while both
    /// were alive, over a window of the match. The counts are cumulative (`within_20m_s` includes
    /// `within_10m_s`) and out of `both_alive_s`; times can be a few seconds off.
    #[tool(
        title = "Distances in a match",
        input_schema = input_schema::<MatchDistanceArgs>(),
        annotations(read_only_hint = true, open_world_hint = true)
    )]
    async fn match_distance(
        &self,
        Parameters(raw): Parameters<rmcp::model::JsonObject>,
    ) -> Result<Json<combat::DistanceReport>, CallToolResult> {
        let a: MatchDistanceArgs = parse(raw)?;
        run(move || combat::distance(a.match_id, a.account_id, a.from_minute, a.until_minute)).await
    }
}
