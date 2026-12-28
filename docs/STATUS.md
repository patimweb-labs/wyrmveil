# Stand

Stand 28.12.2026, Version 0.1.0. Es gibt noch keine App und keine Bildschirmfreigabe.

## V0 · Machbarkeit: Kern auf Linux nachgewiesen

| Punkt | Ergebnis |
| --- | --- |
| RTC-Stack direkt und über erzwungenes TURN | bestanden, siehe [RTC.md](RTC.md) |
| Zugriff auf die wirklich verwendeten Fingerprints | bestanden, auch gegen einen manipulierten Vermittler |
| Rust-Workspace | `rtc`, `session`, `broker` und `client` (Ablauf ohne Fenster). `platform` und `desktop` fehlen noch. |
| CI | `.github/workflows/pruefen.yml`, läuft auf GitHub, sobald der Spiegel aus Gitea eingerichtet ist |
| TailRTC-Sender messen | offen |
| Hardwarepfade, Windows, macOS, Lizenzen der Plattformen | offen |

## Befehle

```sh
cargo fmt --check
cargo clippy --workspace --locked --all-targets -- -D warnings
cargo test --workspace --locked
tests/turn.sh        # braucht podman oder docker
```

## V1 · Nur ansehen: Ablauf fertig, App fehlt

Geprüft mit echtem Vermittler, Gastgeber und Helfer auf einem Linux-Rechner, Bildquelle ist ein Testbild (`crates/client/tests/sitzung.rs`).

| Prüfung | Ergebnis |
| --- | --- |
| Code, Verbindung, Prüftext, Vorschau, Freigabe, Pause, Ende | bestanden |
| Lokaler Stopp | unter 250 ms, der Test verlangt es |
| Ungültiger, abgelaufener, zurückgezogener und schon benutzter Code | gleiche Antwort, keine Verbindung |
| Zwei Helfer gleichzeitig mit demselben Code | genau einer kommt durch |
| Prüftext einer anderen Verbindung | Sitzung endet mit Warnung |
| Helfer mit veränderter App schickt Tasten, Klicks und Freigaben | keine Wirkung |
| Helfer gibt sich beim Vermittler als Gastgeber aus | beide Verbindungen enden |
| Raten von Codes | nach 5 Fehlversuchen je Quelle und Minute gebremst, dazu eine gemeinsame Grenze |

**Entscheidungen.** Der Helfer schickt den vollständigen Prüftext über einen anderen Weg, etwa einen Messenger, der Gastgeber fügt ihn ein. Zum Vorlesen ist er zu lang; eine kurze Variante braucht erst ein geprüftes SAS-Verfahren. TLS übernimmt der Proxy vor dem Vermittler, `WYRMVEIL_PROXY=1` wertet dann die Adresse aus `X-Forwarded-For` aus.

**Es fehlen:** Compose mit coturn, Bildschirmaufnahme mit Vorschau, die App mit Tray, Autostart und den vier Designs von Wyrmchime, der Test zwischen zwei echten Geräten.
