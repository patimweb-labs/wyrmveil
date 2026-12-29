# Wyrmveil

Fernhilfe mit Einmalcode. Wer Hilfe braucht, nennt einen Code, prüft die Gegenstelle und entscheidet dann selbst, was der Helfer sieht. Das Bild läuft verschlüsselt und nach Möglichkeit direkt zwischen beiden Rechnern, den Vermittler betreibst du selbst. Gebaut in Rust für Windows, macOS und Linux.

![Der Helfer sieht den freigegebenen Bildschirm](docs/main.png)

| Start | Code nennen | Gegenstelle prüfen | Einstellungen |
| --- | --- | --- | --- |
| ![Start](docs/start.png) | ![Code](docs/code.png) | ![Prüftext](docs/pruefen.png) | ![Einstellungen](docs/designs.png) |

> **Frühe Version zum Ausprobieren.** Bildschirmfreigabe und Fernsteuerung sind unter Linux auf X11 getestet, unter Wayland, Windows und macOS ist die Fernsteuerung noch experimentell. Eine unabhängige Sicherheitsprüfung steht noch aus. Was geprüft ist, steht in [docs/STATUS.md](docs/STATUS.md).

- **Einmalcode:** zwölf Ziffern, fünf Minuten gültig, nur einmal benutzbar. Wer rät, wird schnell gebremst.
- **Geprüfte Gegenstelle:** Der Helfer schickt einen Prüftext über einen anderen Weg, zum Beispiel per Messenger. Passt er nicht zur Verbindung, endet die Sitzung sofort.
- **Erst Vorschau, dann Freigabe:** Vorher geht kein einziges Bild hinaus. Pause und Ende wirken sofort.
- **Zunächst nur ansehen.** Für einen ganzen Bildschirm lassen sich Maus und Tastatur auf unterstützten Systemen getrennt erlauben. Vor der Eingabe eines Passworts die Freigabe pausieren.
- **Während der Sitzung** zeigt die obere Leiste den Verbindungsweg und die Dauer ab der ersten Freigabe. Der Helfer sieht bei ausreichend Platz auch Auflösung und angezeigte Bilder pro Sekunde. Über das Symbol rechts oben wechselt er ins Vollbild und zurück.
- **Tray und Autostart:** Beim Schließen läuft die App im Tray weiter, eine laufende Freigabe pausiert dabei. Der Autostart ist anfangs aus.
- **Sprachen:** Deutsch, Englisch, Französisch, Spanisch, Italienisch, Portugiesisch, Niederländisch, Polnisch, Tschechisch, Rumänisch, Schwedisch und Ukrainisch.
- **Designs:** Wyrmchime, Königreich, Ödland und Blutpakt, dieselben wie in [Wyrmchime](https://github.com/patimweb-labs/wyrmchime).

## Installieren

| System | Datei | So geht es |
| --- | --- | --- |
| Windows | [Setup](https://github.com/patimweb-labs/wyrmveil/releases/latest/download/Wyrmveil-Windows-Setup.exe) | Öffnen und installieren. Beim ersten Mal „Weitere Informationen“ und „Trotzdem ausführen“ wählen |
| macOS | [Apple-Chip](https://github.com/patimweb-labs/wyrmveil/releases/latest/download/Wyrmveil-macOS-Apple.dmg) · [Intel](https://github.com/patimweb-labs/wyrmveil/releases/latest/download/Wyrmveil-macOS-Intel.dmg) | Öffnen und die App auf „Programme“ ziehen. Beim ersten Mal unter Systemeinstellungen → Datenschutz & Sicherheit erlauben |
| Linux | [Ubuntu, Debian](https://github.com/patimweb-labs/wyrmveil/releases/latest/download/Wyrmveil-Linux.deb) · [Fedora](https://github.com/patimweb-labs/wyrmveil/releases/latest/download/Wyrmveil-Linux.rpm) | Doppelklicken und installieren. Ab Ubuntu 24.04 |

**Updates** meldet die App selbst. Ein Klick auf „Jetzt aktualisieren“ lädt die neue Version, prüft ihre Signatur und installiert sie.

Windows und macOS fragen beim ersten Mal nach, weil die Pakete dort nicht angemeldet sind. Die Prüfsummen stehen beim [Release](https://github.com/patimweb-labs/wyrmveil/releases/latest). Beide Seiten brauchen denselben [Vermittler](#vermittler).

## So läuft eine Sitzung

1. Beide tragen denselben Server ein.
2. Wer Hilfe braucht, wählt **Code erzeugen** und nennt den Code, zum Beispiel am Telefon.
3. Der Helfer gibt ihn ein, wählt **Verbinden** und schickt den vollständigen Prüftext über einen anderen Weg zurück. **Kopieren** funktioniert auch bei eingeklappter Anzeige.
4. Wer Hilfe braucht, fügt den Prüftext ein, wählt Bildschirm oder Fenster und sieht zuerst selbst die Vorschau.
5. **Freigeben** zeigt das Bild, **Pause** und das rote Kreuz nehmen es wieder weg.

[Plattformen, Systemrechte und offene Tests](docs/PLATTFORMEN.md)

## Selbst bauen

Rust 1.100 (wird über `rust-toolchain.toml` gewählt) und ein C++-Compiler. Unter Linux muss das Clang ab Version 21 sein, bei Bedarf über `CC` und `CXX` gewählt. Dazu die Entwicklungspakete von GLib, bei Debian und Ubuntu `libglib2.0-dev`.

```bash
cargo run -p wyrmveil-broker    # Vermittler auf Port 8080
cargo run -p wyrmveil           # App, für die Gegenseite auf demselben Rechner:
WYRMVEIL_PROFILE=/tmp/helfer cargo run -p wyrmveil
```

Als Server in beiden Apps `ws://127.0.0.1:8080/v1/session` eintragen. Unverschlüsselt geht nur zum eigenen Rechner, sonst reicht der Name des Servers, und die App verbindet sich mit `wss://`.

## Vermittler

Er bringt beide Seiten zusammen und sieht weder Bild noch Prüftext. Davor gehört ein Proxy mit HTTPS und eingeschalteten WebSockets.

| Variable | Wirkung |
| --- | --- |
| `WYRMVEIL_PROXY` | `1`, wenn ein Proxy davor steht. Dann zählt für die Bremse die Adresse aus `X-Forwarded-For` |
| `WYRMVEIL_TURN_URLS` | Adressen eines TURN-Servers wie coturn, durch Leerzeichen getrennt. Nötig, wenn keine direkte Verbindung zustande kommt |
| `WYRMVEIL_TURN_GEHEIMNIS` | Gemeinsames Geheimnis mit dem TURN-Server, mindestens 32 Zeichen |
| `WYRMVEIL_PROFILE` | Ordner für die Einstellungen der App |

## Mehr

[Stand und Prüfungen](docs/STATUS.md) · [Ziel](docs/PLAN.md) · [Technik und Sicherheitsgrenzen](ARCHITEKTUR.md) · [Wahl des Videowegs](docs/RTC.md)

Entwickelt auf Gitea, hier gespiegelt. Lizenz: GPL-3.0-only. Schriften und Symbole stehen unter eigenen freien Lizenzen, siehe `crates/desktop/assets/`.
