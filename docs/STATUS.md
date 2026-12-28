# Stand

Stand 28.12.2026, Version 0.1.0. Es gibt noch keine App und keine Bildschirmfreigabe.

## V0 · Machbarkeit: Kern auf Linux nachgewiesen

| Punkt | Ergebnis |
| --- | --- |
| RTC-Stack direkt und über erzwungenes TURN | bestanden, siehe [RTC.md](RTC.md) |
| Zugriff auf die wirklich verwendeten Fingerprints | bestanden, auch gegen einen manipulierten Vermittler |
| Rust-Workspace | bisher nur `rtc`. `session`, `broker`, `platform` und `desktop` entstehen mit V1. |
| CI | `.github/workflows/pruefen.yml`, noch nie gelaufen |
| TailRTC-Sender messen | offen |
| Hardwarepfade, Windows, macOS, Lizenzen der Plattformen | offen |

## Befehle

```sh
cargo fmt --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
tests/turn.sh        # braucht podman oder docker
```

## Als Nächstes: V1

Vermittler mit Einmalcode, Zustände und Rechte ohne Oberfläche, Vergleich der vollständigen Fingerprints, danach Aufnahme und App. Vor dem ersten echten Bildschirm muss der Vergleich der Gegenstelle fertig sein.
