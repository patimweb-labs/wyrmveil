# Stand

Stand 28.12.2026, Version 0.1.0. Die App kann auf Linux (X11) einen Bildschirm zeigen. Kein Release, nicht unabhängig geprüft.

## V0 · Machbarkeit: Kern auf Linux nachgewiesen

| Punkt | Ergebnis |
| --- | --- |
| RTC-Stack direkt und über erzwungenes TURN | bestanden, siehe [RTC.md](RTC.md) |
| Zugriff auf die wirklich verwendeten Fingerprints | bestanden, auch gegen einen manipulierten Vermittler |
| Rust-Workspace | `rtc`, `session`, `broker` `client` (Ablauf ohne Fenster) und `desktop` (App samt Aufnahme). |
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

## App

`cargo run -p wyrmveil`, daneben `cargo run -p wyrmveil-broker`. Als Server `ws://127.0.0.1:8080/v1/session` eintragen, unverschlüsselt geht nur zum eigenen Rechner.

| Prüfung | Ergebnis |
| --- | --- |
| Zwei Apps auf zwei virtuellen X11-Bildschirmen: Code, Prüftext, echte Aufnahme, Freigabe, Pause, Ende | bestanden |
| Tray, Schließen, zweiter Start, Beenden unter KDE Wayland | bestanden |
| 12 Sprachen vollständig, vier Designs | bestanden |
| Bildschirmauswahl unter Wayland (Portal) | offen, braucht einen Menschen |
| Windows und macOS | offen |

Schließt der Gastgeber das Fenster, pausiert die Freigabe: Niemand soll gezeigt werden, ohne es zu sehen. Theme, Bedienelemente und Tray sind Kopien aus Wyrmchime, es gibt keine Abhängigkeit.

**Es fehlen:** Compose mit coturn, Updates aus der App, Pakete, der Test zwischen zwei echten Geräten.
