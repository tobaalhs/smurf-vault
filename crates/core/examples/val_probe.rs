//! Prueba manual de Valorant con la sesión del Riot Client: lee el rango, nombre, tarjeta y nivel
//! de la cuenta abierta e imprime un resumen (sin tokens).
//!   cargo run -p sv-core --example val_probe
use sv_core::valorant;

fn main() {
    let s = match valorant::session(None) {
        Ok(s) => s,
        Err(e) => return println!("sin sesión: {e}"),
    };
    println!("región {} · shard {} · versión {}", s.region, s.shard, s.client_version);
    println!("puuid (Riot Client): {}…", &s.puuid[..8.min(s.puuid.len())]);
    // ¿Es el mismo PUUID que ve el cliente de LoL?
    let lol = sv_core::lcu::lcu().get("/lol-summoner/v1/current-summoner").and_then(|v| v["puuid"].as_str().map(str::to_string));
    match lol {
        Some(p) => println!("puuid (cliente de LoL) igual: {}", p == s.puuid),
        None => println!("cliente de LoL cerrado: no se compara el puuid"),
    }
    let act = match s.active_act() {
        Ok(a) => a,
        Err(e) => return println!("acto: {e}"),
    };
    println!("acto en curso: {act}");
    println!("mmr de un puuid inventado: {:?}", s.mmr("P1-demo", &act).map(|i| i.tier));
    println!("nombres de un puuid inventado: {:?}", s.names(&["P1-demo".to_string()]));
    match valorant::read_current(None) {
        Ok((_, i)) => {
            println!("{}#{} · rango {} · {} RR · {}V/{}P · mejor {} · último {:?}", i.game_name, i.tag_line, i.tier, i.rr, i.wins, i.games, i.peak_tier, i.last_rr);
            println!("tarjeta {:?} · nivel {:?} · partidas {}", i.card_id, i.level, i.matches.len());
            for m in i.matches.iter().take(3) {
                println!("  partida {} · {:+} RR · rango después {}", m.start, m.rr_earned, m.tier_after);
            }
        }
        Err(e) => println!("lectura: {e}"),
    }
    let tiers = valorant::load_tiers(&std::env::temp_dir().join("sv-val-tiers.json"));
    println!("rangos de valorant-api.com: {} (p. ej. {:?})", tiers.len(), tiers.iter().find(|t| t.tier == 15).map(|t| &t.name));
}
