//! Valorant: rango, nombre, tarjeta y nivel con las APIs del juego (no oficiales, documentadas en
//! valapidocs.techchrism.me), usando la sesión del Riot Client como hace el juego: no hace falta API
//! key ni tener Valorant abierto.
//!
//! - Los tokens salen de la API local del Riot Client (`/entitlements/v1/token`, con su lockfile).
//! - La región y el shard (`glz-{región}-1.{shard}.a.pvp.net`) y la versión del cliente salen del
//!   registro de Valorant (ShooterGame.log); si no está, el shard sale del servidor de la cuenta y la
//!   versión de valorant-api.com.
//! - El rango (MMR) y los nombres se pueden pedir para cualquier PUUID; la tarjeta y el nivel, solo
//!   de la cuenta con sesión.
//! - Los nombres e íconos de los rangos vienen de valorant-api.com (sitio de terceros, no de Riot).
//!
//! Bloqueante: se llama desde hilos de fondo.
use crate::lcu::lcu;
use crate::model::{ValorantInfo, ValorantMatch};
use crate::switcher::riot_client_lockfile;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Plataforma del cliente (JSON en base64 con platformType PC / Windows), el valor de ejemplo de la
/// documentación.
const CLIENT_PLATFORM: &str = "ew0KCSJwbGF0Zm9ybVR5cGUiOiAiUEMiLA0KCSJwbGF0Zm9ybU9TIjogIldpbmRvd3MiLA0KCSJwbGF0Zm9ybU9TVmVyc2lvbiI6ICIxMC4wLjE5MDQyLjEuMjU2LjY0Yml0IiwNCgkicGxhdGZvcm1DaGlwc2V0IjogIlVua25vd24iDQp9";

/// Sesión de Valorant de la cuenta abierta en el Riot Client.
#[derive(Clone, Debug)]
pub struct Session {
    pub access_token: String,
    pub entitlement: String,
    /// PUUID de la cuenta con sesión.
    pub puuid: String,
    /// Región del juego (latam, br, na, eu, ap, kr) y shard (na, eu, ap, kr, pbe).
    pub region: String,
    pub shard: String,
    pub client_version: String,
}

fn shooter_log() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("VALORANT").join("Saved").join("Logs").join("ShooterGame.log")
}

/// Región, shard y versión del cliente que dejó el registro de Valorant (de la última vez que se abrió).
pub fn log_info(path: &Path) -> (Option<(String, String)>, Option<String>) {
    let Ok(bytes) = std::fs::read(path) else { return (None, None) };
    let text = String::from_utf8_lossy(&bytes);
    let re = regex::Regex::new(r"https://glz-([a-z]+)-1\.([a-z]+)\.a\.pvp\.net").unwrap();
    let region_shard = re.captures(&text).map(|c| (c[1].to_string(), c[2].to_string()));
    let version = text
        .lines()
        .find_map(|l| l.split_once("CI server version:").map(|(_, v)| v.trim().to_string()))
        .filter(|v| !v.is_empty());
    (region_shard, version)
}

/// Región y shard según el servidor de LoL de la cuenta (por si no está el registro de Valorant).
pub fn region_for_server(server: &str) -> Option<(&'static str, &'static str)> {
    Some(match server {
        "LAS" | "LAN" => ("latam", "na"),
        "BR" => ("br", "na"),
        "NA" => ("na", "na"),
        "EUW" | "EUNE" | "TR" | "RU" => ("eu", "eu"),
        "KR" => ("kr", "kr"),
        "JP" | "OCE" => ("ap", "ap"),
        _ => return None,
    })
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(12)).user_agent("smurf-vault").build()
}

/// Versión actual del cliente según valorant-api.com (si no hay registro de Valorant).
fn remote_client_version() -> Option<String> {
    let v: Value = agent().get("https://valorant-api.com/v1/version").call().ok()?.into_json().ok()?;
    v["data"]["riotClientVersion"].as_str().map(str::to_string)
}

/// Región y shard de los parámetros con que el Riot Client lanzó Valorant (solo con el juego
/// abierto): -ares-deployment=latam y -config-endpoint=https://shared.na.a.pvp.net.
fn region_from_running_game(conn: &crate::lcu::Conn) -> Option<(String, String)> {
    let (status, v) = lcu().raw_request(conn, "GET", "/product-session/v1/external-sessions", None).ok()?;
    if status != 200 {
        return None;
    }
    let session = v.as_object()?.values().find(|s| s["productId"] == "valorant")?;
    let args: Vec<&str> = session["launchConfiguration"]["arguments"].as_array()?.iter().filter_map(|a| a.as_str()).collect();
    let region = args.iter().find_map(|a| a.strip_prefix("-ares-deployment="))?.to_string();
    let shard = args.iter().find_map(|a| a.strip_prefix("-config-endpoint=https://shared."))?.split('.').next()?.to_string();
    Some((region, shard))
}

/// Últimos región, shard y versión que sirvieron: el registro de Valorant se reescribe al abrir el
/// juego y por un rato no los trae.
static LAST_GOOD: std::sync::Mutex<Option<(String, String, String)>> = std::sync::Mutex::new(None);

/// Abre la sesión con la cuenta que tiene el Riot Client. `server` (de la cuenta) sirve de respaldo
/// para la región si Valorant nunca se abrió en este PC.
pub fn session(server_hint: Option<&str>) -> Result<Session, String> {
    let (_, conn) = riot_client_lockfile().ok_or("El Riot Client no está abierto")?;
    let (status, tok) = lcu().raw_request(&conn, "GET", "/entitlements/v1/token", None)?;
    if status != 200 {
        return Err("Inicia sesión en el Riot Client".into());
    }
    let s = |k: &str| tok[k].as_str().unwrap_or("").to_string();
    let (access_token, entitlement, puuid) = (s("accessToken"), s("token"), s("subject"));
    if access_token.is_empty() || entitlement.is_empty() || puuid.is_empty() {
        return Err("El Riot Client no entregó la sesión".into());
    }
    let (region_shard, version) = log_info(&shooter_log());
    let last = LAST_GOOD.lock().unwrap().clone();
    let (region, shard) = region_shard
        .or_else(|| region_from_running_game(&conn))
        .or_else(|| last.as_ref().map(|(r, s, _)| (r.clone(), s.clone())))
        .or_else(|| server_hint.and_then(region_for_server).map(|(r, s)| (r.to_string(), s.to_string())))
        .ok_or("No sé la región de Valorant: abre VALORANT una vez")?;
    let client_version = version
        .or_else(|| last.map(|(_, _, v)| v))
        .or_else(remote_client_version)
        .ok_or("No sé la versión de Valorant: abre VALORANT una vez")?;
    *LAST_GOOD.lock().unwrap() = Some((region.clone(), shard.clone(), client_version.clone()));
    Ok(Session { access_token, entitlement, puuid, region, shard, client_version })
}

impl Session {
    fn request(&self, method: &str, url: &str, body: Option<&Value>) -> Result<Value, String> {
        let req = agent()
            .request(method, url)
            .set("X-Riot-ClientPlatform", CLIENT_PLATFORM)
            .set("X-Riot-ClientVersion", &self.client_version)
            .set("X-Riot-Entitlements-JWT", &self.entitlement)
            .set("Authorization", &format!("Bearer {}", self.access_token));
        let res = match body {
            Some(b) => req.send_json(b),
            None => req.call(),
        };
        match res {
            Ok(r) => r.into_json().map_err(|e| e.to_string()),
            Err(ureq::Error::Status(404, _)) => Ok(Value::Null),
            Err(ureq::Error::Status(code, _)) => {
                // Qué se pedía (sin dominio ni PUUID), para saber en qué paso falló.
                let what = url.split(".net").nth(1).unwrap_or(url).split('/').filter(|p| !p.is_empty()).take(2).collect::<Vec<_>>().join("/");
                Err(format!("Valorant respondió {code} ({what})"))
            }
            Err(e) => Err(format!("No se pudo conectar con Valorant: {e}")),
        }
    }

    fn pd(&self, path: &str) -> String {
        format!("https://pd.{}.a.pvp.net{path}", self.shard)
    }

    /// ID del acto en curso (la temporada de rango).
    pub fn active_act(&self) -> Result<String, String> {
        let v = self.request("GET", &format!("https://shared.{}.a.pvp.net/content-service/v3/content", self.shard), None)?;
        v["Seasons"]
            .as_array()
            .and_then(|s| s.iter().find(|x| x["Type"] == "act" && x["IsActive"] == true))
            .and_then(|x| x["ID"].as_str())
            .map(str::to_string)
            .ok_or_else(|| "Valorant no informó el acto en curso".to_string())
    }

    /// Rango competitivo del acto `act` y el mejor rango de todas las temporadas.
    pub fn mmr(&self, puuid: &str, act: &str) -> Result<ValorantInfo, String> {
        let v = self.request("GET", &self.pd(&format!("/mmr/v1/players/{puuid}")), None)?;
        Ok(parse_mmr(&v, act))
    }

    /// Nombre#TAG de varios PUUID. Un PUUID inválido hace fallar todo el lote (500): entonces se
    /// piden de a uno y se saltan los que fallan.
    pub fn names(&self, puuids: &[String]) -> Result<Vec<(String, String, String)>, String> {
        if puuids.is_empty() {
            return Ok(Vec::new());
        }
        match self.names_batch(puuids) {
            Ok(list) => Ok(list),
            Err(_) if puuids.len() > 1 => Ok(puuids.iter().filter_map(|p| self.names_batch(std::slice::from_ref(p)).ok()).flatten().collect()),
            Err(e) => Err(e),
        }
    }

    fn names_batch(&self, puuids: &[String]) -> Result<Vec<(String, String, String)>, String> {
        let v = self.request("PUT", &self.pd("/name-service/v2/players"), Some(&json!(puuids)))?;
        Ok(v.as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|p| Some((p["Subject"].as_str()?.to_string(), p["GameName"].as_str()?.to_string(), p["TagLine"].as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Tarjeta de jugador y nivel de la cuenta con sesión. La documentación nombra la v2 de este
    /// endpoint, pero hoy responde 404; la v3 (comprobada el 2026-12-03) trae lo mismo en Identity.
    pub fn identity(&self) -> Result<(Option<String>, Option<i64>), String> {
        let mut v = Value::Null;
        for version in ["v3", "v2"] {
            v = self.request("GET", &self.pd(&format!("/personalization/{version}/players/{}/playerloadout", self.puuid)), None)?;
            if !v.is_null() {
                break;
            }
        }
        let card = v["Identity"]["PlayerCardID"].as_str().map(str::to_string);
        // El nivel de la carga sale en 0: el real está en Account XP.
        let xp = self.request("GET", &self.pd(&format!("/account-xp/v1/players/{}", self.puuid)), None)?;
        Ok((card, xp["Progress"]["Level"].as_i64()))
    }

    /// Últimas partidas competitivas (las más nuevas primero) con el RR de cada una.
    pub fn competitive_updates(&self, puuid: &str, count: usize) -> Result<Vec<ValorantMatch>, String> {
        let url = self.pd(&format!("/mmr/v1/players/{puuid}/competitiveupdates?startIndex=0&endIndex={count}&queue=competitive"));
        let v = self.request("GET", &url, None)?;
        Ok(parse_updates(&v))
    }
}

/// Lee la respuesta de Player MMR: rango y RR del acto, victorias y partidas, posición en el ranking
/// y el mejor rango que tuvo (de todas las temporadas).
pub fn parse_mmr(v: &Value, act: &str) -> ValorantInfo {
    let seasons = &v["QueueSkills"]["competitive"]["SeasonalInfoBySeasonID"];
    let now = &seasons[act];
    let int = |x: &Value| x.as_i64().unwrap_or(0);
    let mut peak = 0;
    if let Some(all) = seasons.as_object() {
        for s in all.values() {
            peak = peak.max(int(&s["CompetitiveTier"]));
            if let Some(by_tier) = s["WinsByTier"].as_object() {
                for t in by_tier.keys().filter_map(|k| k.parse::<i64>().ok()) {
                    peak = peak.max(t);
                }
            }
        }
    }
    let latest = &v["LatestCompetitiveUpdate"];
    let last_rr = (latest["SeasonID"].as_str() == Some(act)).then(|| int(&latest["RankedRatingEarned"]));
    ValorantInfo {
        tier: int(&now["CompetitiveTier"]),
        rr: int(&now["RankedRating"]),
        wins: int(&now["NumberOfWinsWithPlacements"]),
        games: int(&now["NumberOfGames"]),
        leaderboard_rank: int(&now["LeaderboardRank"]),
        peak_tier: peak,
        season_id: act.to_string(),
        last_rr,
        ..Default::default()
    }
}

pub fn parse_updates(v: &Value) -> Vec<ValorantMatch> {
    v["Matches"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|m| ValorantMatch {
                    start: m["MatchStartTime"].as_i64().unwrap_or(0),
                    rr_earned: m["RankedRatingEarned"].as_i64().unwrap_or(0),
                    tier_after: m["TierAfterUpdate"].as_i64().unwrap_or(0),
                    map_id: m["MapID"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

// ---------- nombres e íconos de los rangos (valorant-api.com) ----------

/// Un rango de Valorant: número, nombre (en español), color y URL del ícono.
#[derive(Clone, Debug, PartialEq)]
pub struct Tier {
    pub tier: i64,
    pub name: String,
    pub color: String,
    pub icon: String,
}

/// Rangos del episodio actual (valorant-api.com/v1/competitivetiers, el último conjunto de la lista).
pub fn parse_tiers(v: &Value) -> Vec<Tier> {
    let Some(set) = v["data"].as_array().and_then(|d| d.last()) else { return Vec::new() };
    set["tiers"]
        .as_array()
        .map(|tiers| {
            tiers
                .iter()
                .filter_map(|t| {
                    Some(Tier {
                        tier: t["tier"].as_i64()?,
                        name: t["tierName"].as_str().unwrap_or("").to_string(),
                        color: t["color"].as_str().unwrap_or("").to_string(),
                        icon: t["smallIcon"].as_str().unwrap_or("").to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Baja los rangos (en español) y los guarda en `cache`; si no hay internet, usa los guardados.
pub fn load_tiers(cache: &Path) -> Vec<Tier> {
    let fresh = agent()
        .get("https://valorant-api.com/v1/competitivetiers?language=es-MX")
        .call()
        .ok()
        .and_then(|r| r.into_string().ok())
        .filter(|s| !parse_tiers(&serde_json::from_str(s).unwrap_or(Value::Null)).is_empty());
    if let Some(text) = &fresh {
        let _ = crate::paths::write_atomic(cache, text.as_bytes());
    }
    let text = fresh.or_else(|| std::fs::read_to_string(cache).ok()).unwrap_or_default();
    parse_tiers(&serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Imagen chica de una tarjeta de jugador (valorant-api.com).
pub fn card_url(card_id: &str) -> String {
    format!("https://media.valorant-api.com/playercards/{card_id}/smallart.png")
}

/// Lee de Valorant todo lo de la cuenta con sesión: rango, nombre, tarjeta, nivel y últimas partidas.
pub fn read_current(server_hint: Option<&str>) -> Result<(String, ValorantInfo), String> {
    let s = session(server_hint)?;
    let act = s.active_act()?;
    let mut info = s.mmr(&s.puuid, &act)?;
    if let Some((_, name, tag)) = s.names(std::slice::from_ref(&s.puuid))?.into_iter().next() {
        info.game_name = name;
        info.tag_line = tag;
    }
    if let Ok((card, level)) = s.identity() {
        info.card_id = card;
        info.level = level;
    }
    info.matches = s.competitive_updates(&s.puuid, 10).unwrap_or_default();
    info.region = s.region.clone();
    info.puuid = s.puuid.clone();
    Ok((s.puuid, info))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmr_reads_current_act_and_peak() {
        let v = json!({
            "QueueSkills": { "competitive": { "SeasonalInfoBySeasonID": {
                "act-now": { "CompetitiveTier": 15, "RankedRating": 42, "NumberOfWinsWithPlacements": 12, "NumberOfGames": 20, "LeaderboardRank": 0, "WinsByTier": { "14": 3, "15": 9 } },
                "act-old": { "CompetitiveTier": 18, "RankedRating": 10, "NumberOfWinsWithPlacements": 30, "NumberOfGames": 55, "WinsByTier": { "19": 1 } }
            }}},
            "LatestCompetitiveUpdate": { "SeasonID": "act-now", "RankedRatingEarned": -17 }
        });
        let i = parse_mmr(&v, "act-now");
        assert_eq!((i.tier, i.rr, i.wins, i.games, i.peak_tier, i.last_rr), (15, 42, 12, 20, 19, Some(-17)));
        // Sin partidas en el acto actual: sin rango, pero el mejor rango sigue.
        let i = parse_mmr(&v, "act-nuevo");
        assert_eq!((i.tier, i.peak_tier, i.last_rr), (0, 19, None));
    }

    #[test]
    fn log_gives_region_shard_and_version() {
        let dir = std::env::temp_dir().join(format!("sv-vallog-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("ShooterGame.log");
        std::fs::write(&p, "x\n[a] CI server version: release-13.11-shipping-8-6022148\ncall https://glz-latam-1.na.a.pvp.net/session\n").unwrap();
        let (rs, v) = log_info(&p);
        assert_eq!(rs, Some(("latam".into(), "na".into())));
        assert_eq!(v.as_deref(), Some("release-13.11-shipping-8-6022148"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tiers_take_the_latest_set() {
        let v = json!({ "data": [
            { "tiers": [{ "tier": 3, "tierName": "VIEJO" }] },
            { "tiers": [{ "tier": 0, "tierName": "SIN CLASIFICAR", "smallIcon": "a" }, { "tier": 3, "tierName": "HIERRO 1", "color": "4f514fff", "smallIcon": "b" }] }
        ]});
        let t = parse_tiers(&v);
        assert_eq!(t.len(), 2);
        assert_eq!((t[1].tier, t[1].name.as_str(), t[1].icon.as_str()), (3, "HIERRO 1", "b"));
    }
}
