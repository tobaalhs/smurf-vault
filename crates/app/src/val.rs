//! Valorant en la app: el "modo Valorant" (cuando el juego elegido junto a Jugar es VALORANT, la
//! lista y el detalle muestran el rango de Valorant), la tabla de rangos (nombres e íconos) y las
//! actualizaciones: la cuenta con sesión en el Riot Client sola, y una o todas las cuentas por su
//! PUUID con esa misma sesión (ver sv_core::valorant).
use crate::state::{RiotProgress, Vault};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::WindowExt;
use gpui_kit::*;
use std::sync::atomic::Ordering;
use std::sync::RwLock;
use std::time::Duration;
use sv_core::model::{Account, ValorantInfo};
use sv_core::valorant::{self, Tier};

/// Juego elegido junto a Jugar: 0 LoL, 1 TFT, 2 VALORANT. Define qué rangos se muestran.
static MODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static TIERS: RwLock<Vec<Tier>> = RwLock::new(Vec::new());
/// Resultado de la última lectura automática (para mostrarlo en el detalle si algo falla).
static LAST_STATUS: RwLock<Option<String>> = RwLock::new(None);

/// Qué pasó en la última lectura de la cuenta con sesión, si no se pudo guardar.
pub fn last_status() -> Option<String> {
    LAST_STATUS.read().unwrap().clone()
}

fn set_status(text: Option<String>) {
    *LAST_STATUS.write().unwrap() = text;
}

/// ¿Está el modo Valorant (VALORANT elegido junto a Jugar)?
pub fn active() -> bool {
    MODE.load(Ordering::SeqCst) == 2
}

/// ¿Está el modo TFT (Teamfight Tactics elegido junto a Jugar)?
pub fn tft() -> bool {
    MODE.load(Ordering::SeqCst) == 1
}

/// Pone el modo según el juego elegido. Devuelve true si cambió.
pub fn sync_mode(play_game: &str) -> bool {
    use sv_core::switcher::Game;
    let m = match Game::from_product(play_game) {
        Game::League => 0,
        Game::Tft => 1,
        Game::Valorant => 2,
    };
    MODE.swap(m, Ordering::SeqCst) != m
}

/// Baja (o lee de la caché) los nombres e íconos de los rangos, en segundo plano.
pub fn load_tiers(data_dir: std::path::PathBuf, cx: &mut App) {
    let work = cx.background_spawn(async move { valorant::load_tiers(&data_dir.join("valorant-tiers.json")) });
    cx.spawn(async move |cx| {
        let tiers = work.await;
        *TIERS.write().unwrap() = tiers;
        let _ = cx.update(|cx| cx.refresh_windows());
    })
    .detach();
}

fn tier(n: i64) -> Option<Tier> {
    TIERS.read().unwrap().iter().find(|t| t.tier == n).cloned()
}

/// "PLATINO 1" → "Platino 1" (sin rango con 0).
pub fn tier_name(n: i64) -> String {
    if n == 0 {
        return "Sin rango".into();
    }
    match tier(n) {
        Some(t) if !t.name.is_empty() => {
            let lower = t.name.to_lowercase();
            let mut c = lower.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
        _ => format!("Rango {n}"),
    }
}

pub fn tier_icon(n: i64) -> Option<SharedString> {
    tier(n).map(|t| t.icon).filter(|i| !i.is_empty()).map(SharedString::from)
}

/// Color del rango ("rrggbbaa" de valorant-api.com), o gris si no hay.
pub fn tier_color(n: i64) -> Hsla {
    let parsed = tier(n).filter(|_| n > 0).and_then(|t| u32::from_str_radix(t.color.get(..6)?, 16).ok());
    match parsed {
        Some(rgb) => rgba((rgb << 8) | 0xff).into(),
        None => hsla(0., 0., 0.55, 1.),
    }
}

pub fn info(a: &Account) -> Option<&ValorantInfo> {
    a.valorant.as_ref()
}

/// Para ordenar por rango en el modo Valorant.
pub fn rank_score(a: &Account) -> i64 {
    info(a).map(|v| v.tier * 1000 + v.rr).unwrap_or(-1)
}

/// Asocia la cuenta con sesión en el Riot Client a la de la bóveda (Riot ID y PUUID que falten).
/// Si cambió algo, se guarda; devuelve la cuenta asociada.
fn link_identity(vault: &Entity<Vault>, ident: &sv_core::switcher::RiotIdentity, cx: &mut App) -> Option<String> {
    let res = vault.update(cx, |v, cx| {
        let found = v.store.link_riot_identity(ident);
        if let Ok(Some((_, true))) = &found {
            let _ = v.store.persist();
            v.flush_upload();
            cx.notify();
        }
        found
    });
    res.ok().flatten().map(|(id, _)| id)
}

/// Lee quién tiene la sesión en el Riot Client y la asocia a su cuenta (sin abrir ningún juego).
pub fn link_current(vault: Entity<Vault>, cx: &mut App) {
    let work = cx.background_spawn(async { sv_core::switcher::riot_client_identity() });
    cx.spawn(async move |cx| {
        if let Some(ident) = work.await {
            let _ = cx.update(|cx| link_identity(&vault, &ident, cx));
        }
    })
    .detach();
}

/// Después de iniciar sesión con Jugar: espera a que el Riot Client tenga la sesión (hasta 60 s) y
/// la asocia a esa cuenta. En el modo Valorant, además lee su rango.
pub fn link_after_login(vault: Entity<Vault>, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            for _ in 0..30 {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let ident = cx.background_executor().spawn(async { sv_core::switcher::riot_client_identity() }).await;
                let Some(ident) = ident else { continue };
                let _ = cx.update(|window, cx| {
                    link_identity(&vault, &ident, cx);
                    if active() {
                        read_current(vault.clone(), false, window, cx);
                    }
                });
                return;
            }
        })
        .detach();
}

/// Lee la cuenta con sesión en el Riot Client y la guarda en su cuenta (si está en la bóveda).
/// `manual` avisa el resultado; si no, es silenciosa.
pub fn read_current(vault: Entity<Vault>, manual: bool, window: &mut Window, cx: &mut App) {
    let work = cx.background_spawn(async move { (valorant::read_current(None), sv_core::switcher::riot_client_identity()) });
    window
        .spawn(cx, async move |cx| {
            let (res, ident) = work.await;
            cx.update(|window, cx| {
                // Primero se asocia la cuenta (por PUUID, usuario de login o Riot ID del Riot Client).
                let linked = ident.as_ref().and_then(|i| link_identity(&vault, i, cx));
                let (puuid, info) = match res {
                    Ok(r) => r,
                    Err(e) => {
                        set_status(Some(e.clone()));
                        window.refresh();
                        if manual {
                            window.push_notification(Notification::error(e), cx);
                        }
                        return;
                    }
                };
                let name = format!("{}#{}", info.game_name, info.tag_line);
                let mut id = linked.or_else(|| vault.read(cx).store.find_valorant(&puuid, &info.game_name, &info.tag_line));
                // Solo en desarrollo: SV_DEV_VALORANT pone lo leído en la primera cuenta de la bóveda de
                // prueba (para ver el modo Valorant con datos reales).
                #[cfg(debug_assertions)]
                if id.is_none() && std::env::var("SV_DEV_VALORANT").is_ok() {
                    id = vault.read(cx).store.data().and_then(|d| d.accounts.first().map(|a| a.id.clone()));
                }
                set_status(id.is_none().then(|| format!("{name} está abierta en el Riot Client pero no está guardada en tu bóveda")));
                window.refresh();
                match id {
                    Some(id) => {
                        let res = vault.update(cx, |v, cx| v.change(cx, |s| s.set_valorant(&id, info)));
                        match res {
                            Ok(()) if manual => window.push_notification(Notification::success(format!("{name} actualizada en VALORANT")), cx),
                            Err(e) if manual => window.push_notification(Notification::error(e), cx),
                            _ => {}
                        }
                    }
                    None if manual => window.push_notification(Notification::info(format!("{name} no está guardada en la bóveda")), cx),
                    None => {}
                }
            })
            .ok();
        })
        .detach();
}

/// Una cuenta a actualizar: id, PUUID, Riot ID y servidor.
struct Target {
    id: String,
    puuid: String,
    name: String,
    tag: String,
    server: String,
}

/// Actualiza el rango de Valorant de `ids` (todas si es None) con la sesión del Riot Client: el MMR
/// y los nombres se pueden pedir para cualquier PUUID. Antes de guardar se comprueba que el nombre
/// que devuelve Valorant sea el Riot ID de la cuenta.
pub fn refresh(vault: Entity<Vault>, ids: Option<Vec<String>>, window: &mut Window, cx: &mut App) {
    if vault.read(cx).riot_busy {
        window.push_notification(Notification::error("Ya se están actualizando las cuentas"), cx);
        return;
    }
    let (targets, unlinked): (Vec<Target>, usize) = {
        let Some(data) = vault.read(cx).store.data() else { return };
        let chosen: Vec<&Account> = data.accounts.iter().filter(|a| ids.as_ref().is_none_or(|ids| ids.contains(&a.id))).collect();
        let targets: Vec<Target> = chosen
            .iter()
            .filter_map(|a| {
                let puuid = a.valorant.as_ref().map(|v| v.puuid.clone()).filter(|p| !p.is_empty()).or_else(|| a.puuid.clone())?;
                Some(Target { id: a.id.clone(), puuid, name: a.game_name.clone(), tag: a.tag_line.clone(), server: a.server.clone() })
            })
            .collect();
        let unlinked = chosen.len() - targets.len();
        (targets, unlinked)
    };
    if targets.is_empty() {
        window.push_notification(Notification::info("Ninguna cuenta está vinculada todavía: entra una vez con cada una para leerla"), cx);
        return;
    }
    let all = ids.is_none();
    let total = targets.len();
    vault.update(cx, |v, cx| {
        v.riot_busy = true;
        v.riot_progress = all.then(|| RiotProgress { done: 0, total, name: String::new() });
        cx.notify();
    });
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<(usize, String)>();
    let work = cx.background_spawn(async move {
        let session = valorant::session(None)?;
        let act = session.active_act()?;
        let names = session.names(&targets.iter().map(|t| t.puuid.clone()).collect::<Vec<_>>()).unwrap_or_default();
        let mut out: Vec<(String, ValorantInfo)> = Vec::new();
        let (mut other_region, mut mismatched, mut bad_puuid, mut errors) = (0usize, 0usize, 0usize, Vec::<String>::new());
        for (i, t) in targets.iter().enumerate() {
            let _ = tx.unbounded_send((i, if t.name.is_empty() { String::new() } else { format!("{}#{}", t.name, t.tag) }));
            // Otra región de Valorant: esta sesión no la puede leer.
            if valorant::region_for_server(&t.server).is_some_and(|(_, shard)| shard != session.shard) {
                other_region += 1;
                continue;
            }
            let found = names.iter().find(|(p, _, _)| *p == t.puuid);
            let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
            if let Some((_, n, g)) = found {
                if !t.name.is_empty() && !(same(n, &t.name) && same(g, &t.tag)) {
                    mismatched += 1;
                    continue;
                }
            }
            match session.mmr(&t.puuid, &act) {
                Ok(mut info) => {
                    info.puuid = t.puuid.clone();
                    if let Some((_, n, g)) = found {
                        info.game_name = n.clone();
                        info.tag_line = g.clone();
                    }
                    info.matches = session.competitive_updates(&t.puuid, 10).unwrap_or_default();
                    if t.puuid == session.puuid {
                        if let Ok((card, level)) = session.identity() {
                            info.card_id = card;
                            info.level = level;
                        }
                    }
                    info.region = session.region.clone();
                    out.push((t.id.clone(), info));
                }
                // 400: Valorant no reconoce ese PUUID (la cuenta no está vinculada de verdad).
                Err(e) if e.contains(" 400 ") => bad_puuid += 1,
                Err(e) => errors.push(e),
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Ok::<_, String>((out, other_region, mismatched, bad_puuid, errors))
    });
    let progress_vault = vault.clone();
    window
        .spawn(cx, async move |cx| {
            while let Some((done, name)) = futures::StreamExt::next(&mut rx).await {
                if all {
                    let _ = progress_vault.update(cx, |v, cx| {
                        v.riot_progress = Some(RiotProgress { done, total, name });
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    window
        .spawn(cx, async move |cx| {
            let res = work.await;
            cx.update(|window, cx| {
                vault.update(cx, |v, cx| {
                    v.riot_busy = false;
                    v.riot_progress = None;
                    cx.notify();
                });
                match res {
                    Err(e) => window.push_notification(Notification::error(format!("VALORANT: {e}")), cx),
                    Ok((out, other_region, mismatched, bad_puuid, errors)) => {
                        let ok = out.len();
                        let saved = vault.update(cx, |v, cx| {
                            v.change(cx, |s| {
                                for (id, info) in out {
                                    s.set_valorant(&id, info)?;
                                }
                                Ok::<_, String>(())
                            })
                        });
                        if let Err(e) = saved {
                            window.push_notification(Notification::error(e), cx);
                            return;
                        }
                        let mut text = match (all, ok) {
                            (true, _) => format!("{ok} de {total} cuentas actualizadas en VALORANT"),
                            (false, 0) => "No se actualizó en VALORANT".to_string(),
                            (false, _) => "Cuenta actualizada en VALORANT".to_string(),
                        };
                        let skipped = [
                            (other_region, "de otra región"),
                            (mismatched, "con otro nombre en VALORANT"),
                            (unlinked + bad_puuid, "sin vincular"),
                        ];
                        let notes: Vec<String> = skipped.iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{n} {what}")).collect();
                        if !notes.is_empty() {
                            text = format!("{text} ({})", notes.join(", "));
                        }
                        let n = if ok > 0 { Notification::success(text) } else { Notification::info(text) };
                        window.push_notification(n, cx);
                        for e in errors.iter().take(2) {
                            window.push_notification(Notification::error(format!("VALORANT: {e}")), cx);
                        }
                    }
                }
            })
            .ok();
        })
        .detach();
}
