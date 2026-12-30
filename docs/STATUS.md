# Stand

Stand 30.12.2026, Version 0.3.1. Die Bildschirmübertragung wurde auf X11 und KDE Wayland getestet. Das erste Release dient dem Ausprobieren, nicht unabhängig geprüft.

## 0.3.1

- Schließt die Schwachstelle RUSTSEC-2026-0740 in der Bibliothek zbus (Linux). Das Protokoll ist wie in 0.3.0.
- **Verbindungsaufbau blieb selten hängen:** Der Helfer schickte seine erste Nachricht, bevor der Nachrichtenkanal offen war. Sie ging verloren, und die Prüfnummer erschien nie. Jetzt gilt die Verbindung erst mit offenem Kanal als fertig. Alle Sitzungstests achtfach gleichzeitig unter Last: vorher 5 von 113 Läufen gescheitert, danach 0 von 288.

## Sicherheit in 0.3.0

- **Kurze Nummer statt langem Text.** Beide Seiten steuern 32 zufällige Bytes bei. Der Helfer legt seinen Teil zuerst mit einem HMAC fest, dann nennt der Gastgeber seinen, dann öffnet der Helfer. Die Nummer entsteht aus beiden Teilen und beiden Fingerprints. Wer dazwischen sitzt, hat genau einen Versuch unter 100 Millionen. Die neunte Ziffer erkennt Tippfehler. Code: `crates/session/src/number.rs`.
- Eine falsche Nummer, ein nachträglich geänderter Teil oder andere Fingerprints beenden die Sitzung mit Warnung. Hat eine Seite noch 0.2.0, bleibt es beim Prüftext.
- **Releases:** signierte Prüfsummen, Herkunftsnachweis von GitHub, alle fremden Aktionen auf einen festen Commit gesetzt.
- Geprüft auf Linux mit `cargo test --workspace --locked`. `a_picture_only_after_release` misst Bilder in Echtzeit und scheiterte einmal, als vier Testläufe gleichzeitig liefen; allein bestand er dreimal hintereinander.
- **Offen:** Das Verfahren folgt einem bekannten Muster, ist hier aber weder unabhängig geprüft noch formal bewiesen. Die Videoverbindung (DTLS-SRTP von WebRTC) hat keinen Schutz gegen das spätere Entschlüsseln aufgezeichneter Sitzungen mit einem Quantencomputer.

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

## V1 · Nur ansehen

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

**Entscheidungen.** Der Helfer liest eine kurze Nummer vor (seit 0.3.0, siehe oben), der vollständige Prüftext bleibt für ältere Versionen. TLS übernimmt der Proxy vor dem Vermittler, `WYRMVEIL_PROXY=1` wertet dann die Adresse aus `X-Forwarded-For` aus.

## App

`cargo run -p wyrmveil`, daneben `cargo run -p wyrmveil-broker`. Als Server `ws://127.0.0.1:8080/v1/session` eintragen, unverschlüsselt geht nur zum eigenen Rechner.

| Prüfung | Ergebnis |
| --- | --- |
| Zwei Apps auf zwei virtuellen X11-Bildschirmen: Code, Prüftext, echte Aufnahme, Freigabe, Pause, Ende | bestanden |
| Tray, Schließen, zweiter Start, Beenden unter KDE Wayland | bestanden |
| 12 Sprachen vollständig, vier Designs | bestanden |
| KDE Wayland · RemoteDesktop-Portal, PipeWire, zwei lokale Clients, Vorschau, Bildempfang, Mausbewegungen, Pause und Ende | bestanden, siehe [Plattformen](PLATTFORMEN.md) |
| Windows und macOS | offen |

## V2 · Fernsteuerung unter X11 nachgewiesen

Zwei echte Apps auf getrennten virtuellen X11-Bildschirmen, ein Texteditor beim Gastgeber, eigener Vermittler.

| Prüfung | Ergebnis |
| --- | --- |
| Klicken und Tippen ohne Erlaubnis | keine Wirkung |
| Anfrage, Erlaubnis, Klick an die gewünschte Stelle | bestanden, höchstens 2 Pixel daneben |
| `Hallo Welt, Zebra @ 50% {x}` und `äöüß€ÄÉ` tippen, mit Strg+S speichern | Datei stimmt Zeichen für Zeichen |
| Stopp, während der Helfer mit gedrückter Taste zieht | Taste losgelassen, spätere Mausbewegungen und Tasten ohne Wirkung |

Bei der Abnahme behoben:

- **macOS.** Tastenkürzel fragten die Tastaturbelegung außerhalb des Hauptthreads ab, neuere Versionen beenden Programme dafür. Nur gegen das Mac-Ziel geprüft, nicht ausgeführt.
- **Wayland, ruhiger Bildschirm.** Ohne Änderung kam kein Bild mehr. Mit einem PipeWire-Testknoten gemessen: vorher 3 Bilder, jetzt 11 in derselben Zeit.
- **Wayland, Ende der Aufnahme.** Gehaltene Tasten werden losgelassen, bevor die Portalsitzung schließt. Nicht mit einem echten Portal getestet.
- **Vermittler unter Windows.** Der Grund für das Ende konnte verloren gehen, weil der Vermittler zu früh auflegte.
- **Hinweis am unteren Rand** wurde zu schmal umbrochen.

Schließt der Gastgeber das Fenster, pausiert die Freigabe: Niemand soll gezeigt werden, ohne es zu sehen. Theme, Bedienelemente und Tray sind Kopien aus Wyrmchime, es gibt keine Abhängigkeit.

## Zeitlich begrenzte Steuerung und Betrieb

Die Freigabe endet auf dem freigebenden Gerät. Der Eingabearbeiter prüft die Frist auch bei wartenden Eingaben. Der Sitzungstest `control_expires_mid_drag_without_stopping_video` prüft das Loslassen der Maustaste während einer Ziehbewegung und das Weiterlaufen der Bildspur. Der reguläre Sitzungstest prüft zusätzlich die Ablehnung einer Anfrage und eine erneute Anfrage.

Unter Linux bestanden der X11-Maustest auf Xvfb und `tests/turn.sh` mit separatem lokalem coturn. Bei diesem TURN-Test kamen 85 Bilder an, Median 20 ms, p95 21 ms. Der Vermittler wurde aus dem Dockerfile gebaut. Docker Compose mit Podman startete Broker und coturn gemeinsam mit lokalen Testports. Der Gesundheitscheck und die Kontrolle des TURN-Prozesses waren erfolgreich. Eine echte öffentliche TURN-Verbindung über diese Compose-Konfiguration steht noch aus.

Die Paket-Workflows und der Updater sind vorhanden. Offen bleiben die Abnahme auf realen Geräten, die in [PLATTFORMEN.md](PLATTFORMEN.md) genannten Systemtests und die unabhängige Prüfung.
