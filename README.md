# Wyrmveil

Fernhilfe mit Einmalcode. Wer Hilfe braucht, nennt einen Code, prüft die Gegenstelle und entscheidet dann selbst, was der Helfer sieht. Das Bild läuft verschlüsselt und nach Möglichkeit direkt zwischen beiden Rechnern, den Vermittler betreibst du selbst. Gebaut in Rust für Windows, macOS und Linux.

![Der Helfer sieht den freigegebenen Bildschirm](docs/main.png)

| Start | Code nennen | Gegenstelle prüfen | Einstellungen |
| --- | --- | --- | --- |
| ![Start](docs/start.png) | ![Code](docs/code.png) | ![Prüftext](docs/pruefen.png) | ![Einstellungen](docs/designs.png) |

> **Frühe Version zum Ausprobieren.** Bildschirmfreigabe und Fernsteuerung sind unter Linux auf X11 getestet, unter Wayland, Windows und macOS ist die Fernsteuerung noch experimentell. Eine unabhängige Sicherheitsprüfung steht noch aus. Was geprüft ist, steht in [docs/STATUS.md](docs/STATUS.md).

- **Einmalcode:** zwölf Ziffern, fünf Minuten gültig, nur einmal benutzbar. Wer rät, wird schnell gebremst.
- **Geprüfte Gegenstelle:** Der Helfer liest dir eine neunstellige Nummer vor, zum Beispiel am Telefon. Passt sie nicht zur Verbindung, sitzt jemand dazwischen, und die Sitzung endet sofort. Der lange Prüftext geht weiterhin, etwa mit älteren Versionen.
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

**Echtheit prüfen.** Jedes Release ab dieser Version hat signierte Prüfsummen und einen Herkunftsnachweis. Er zeigt, dass GitHub die Datei aus dem öffentlichen Quelltext gebaut hat:

```bash
gh attestation verify Wyrmveil-Linux.deb --repo patimweb-labs/wyrmveil
```

`SHA256SUMS.sig` ist die Ed25519-Unterschrift unter `SHA256SUMS`, unser öffentlicher Schlüssel ist `c960c796721cbffc320eec58e713305858ad7fc2b3c7a3ee1fbe5afcc4440386`.

## Meine Server

![SSH, SFTP und RDP in der lokalen Serverliste](docs/serverliste.png)

Unter **Meine Server → Server hinzufügen** ein Protokoll wählen und dem Ziel einen Namen geben. Die Liste liegt im lokalen Profil. Bestehende Einträge bleiben RDP-Ziele. Wyrmveil speichert keine Kennwörter oder privaten Schlüssel. Anmeldung, Schlüsselprüfung und Datenübertragung übernimmt der jeweilige externe Client. Das Ziel muss über das vorhandene Netzwerk erreichbar sein. Der Wyrmveil-Vermittler ist an diesen Verbindungen nicht beteiligt.

### SSH und Dateien

Für **SSH/SFTP** zum Beispiel `mira@lab.example:2222`, `lab.example` oder `mira@[2001:db8::1]:2222` eintragen. Benutzername und Port sind optional. Ohne expliziten Port verwendet der Client seine Voreinstellung, normalerweise 22. **Terminal** öffnet SSH, **Dateien** öffnet denselben Server per SFTP. Für den Dateitransfer muss der Zielserver SFTP anbieten. Ein Windows-Server mit ausschließlich RDP benötigt dafür einen eigenen SFTP-Dienst.

| System | Terminal | Dateien |
| --- | --- | --- |
| Linux | OpenSSH im verfügbaren Terminal, bevorzugt Konsole | Dolphin, Nautilus, Thunar, Nemo oder PCManFM-Qt mit SFTP-Unterstützung. Fehlt ein solcher Dateimanager, startet `sftp` im Terminal. |
| Windows | OpenSSH-Client `ssh.exe` | WinSCP bei Installation unter „Programme“, sonst OpenSSH `sftp.exe` in einem Konsolenfenster |
| macOS | Registrierte App für `ssh://` | Registrierte App für `sftp://` erforderlich |

Im grafischen Dateimanager lassen sich Dateien zwischen lokalen Ordnern und Server kopieren. Im SFTP-Terminal lädt `put datei.txt` eine Datei hoch und `get datei.txt` lädt sie herunter. SSH-Aliase aus der eigenen Konfiguration werden nicht von jedem Dateimanager erkannt. Im Zweifel Hostnamen und Port angeben.

### RDP und Zwischenablage

Für **RDP** einen Hostnamen oder eine IP-Adresse eintragen, beispielsweise `win01.example:3390`. Ohne Port gilt 3389. **Verbinden** öffnet unter Linux den registrierten Handler für `rdp://` (etwa KRDC), unter Windows die Remotedesktopverbindung und unter macOS die für `.rdp` registrierte App.

Unter Windows und macOS lässt sich **Zwischenablage teilen** pro Ziel aktivieren. Diese Option ist standardmäßig aus. Nur auf vertrauenswürdigen Rechnern aktivieren, da auch andere Inhalte der Zwischenablage sichtbar werden können. Beim Öffnen die Freigabe gegebenenfalls im RDP-Client bestätigen. Unter Linux verwaltet der RDP-Client diese Einstellung selbst. Ob sich neben Text auch Dateien kopieren lassen, hängt von Client und Serverrichtlinien ab. Wyrmveil fordert keine Freigabe lokaler Laufwerke an. [Microsoft beschreibt die möglichen Umleitungen beim Öffnen einer RDP-Datei.](https://learn.microsoft.com/windows-server/remote/remote-desktop-services/remotepc/understanding-security-warnings)

Unter **Einstellungen → Dieses Gerät** lässt sich der lokale Start bei der Anmeldung aktivieren. Dabei wird auch das Weiterlaufen im Tray eingeschaltet. Das lässt sich separat abschalten. Der Autostart des Clients ist für die Anmeldung am Windows-Server optional.

## So läuft eine Sitzung

1. Beide tragen denselben Server ein.
2. Wer Hilfe braucht, wählt **Code erzeugen** und nennt den Code, zum Beispiel am Telefon.
3. Der Helfer gibt ihn ein, wählt **Verbinden** und liest die angezeigte Nummer vor oder schickt sie über einen anderen Weg.
4. Wer Hilfe braucht, gibt die Nummer ein, wählt Bildschirm oder Fenster und sieht zuerst selbst die Vorschau.
5. **Freigeben** zeigt das Bild, **Pause** und das rote Kreuz nehmen es wieder weg.

**Steuerung freigeben.** Du kannst die Anfrage auch ablehnen. Für eine Freigabe wählst du Maus und Tastatur getrennt. Voreingestellt sind nur die Maus und zehn Minuten. Du kannst zwei, zehn oder dreißig Minuten wählen. Die eingeblendete Leiste zeigt die verbleibende Zeit. „Stopp“ entzieht die Steuerung sofort. Nach Ablauf läuft nur die Bildübertragung weiter. Für eine weitere Freigabe ist deine erneute Zustimmung nötig.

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

### Docker Compose

Für einen lokalen Test im Projektordner `docker compose up -d --build` ausführen und in beiden Apps `ws://127.0.0.1:8097/v1/session` einstellen. Mit `curl -fsS http://127.0.0.1:8097/gesund` prüfst du, ob der Vermittler antwortet. Zum Stoppen dient `docker compose down`.

Für den Internetbetrieb eine eigene `.env` nach [.env.example](.env.example) anlegen. Der Vermittler lauscht auf dem Host nur an der Loopback-Adresse. Einen HTTPS-Reverse-Proxy auf demselben Host für `/v1/session` einrichten, WebSocket-Upgrades erlauben und `X-Forwarded-For` mit der tatsächlichen Clientadresse setzen. Erst dann `WYRMVEIL_PROXY=1` verwenden. Die Apps verbinden sich über den öffentlichen Namen des Proxys.

### Zu Hause hinter einem Router

Im Ordner [server/](server/) liegt ein Aufbau mit Vermittler und TURN-Server, für den am Router nur ein UDP-Port offen sein muss. Er kommt auch mit wechselnder Internetadresse zurecht. `server/.env.example` nach `server/.env` kopieren, ausfüllen und im Ordner `server` `docker compose up -d --build` starten. Davor gehört ein Proxy mit HTTPS und WebSockets.

### Optionaler TURN-Server

Für eine direkte Verbindung genügt der Vermittler. Wenn die beteiligten Netze keine direkte Verbindung zulassen, kann ein TURN-Server das Bild weiterleiten. Für einen vorhandenen Server die URLs und das gemeinsame Geheimnis in der Basis-Konfiguration eintragen. Für den mitgelieferten coturn-Dienst unter Linux wie folgt vorgehen.

1. `WYRMVEIL_TURN_IP` in der lokalen `.env` auf die öffentliche IPv4-Adresse setzen. Als `WYRMVEIL_TURN_GEHEIMNIS` die Ausgabe von `openssl rand -hex 32` eintragen. Die Datei nur für das eigene Konto lesbar machen.
2. UDP 3478 und UDP 49200–49231 am Server zulassen. Hinter NAT diese Ports ohne Umnummerierung weiterleiten. Dieser Dienst unterstützt IPv4 und UDP. Bei gesperrtem UDP ist ein externer TURN-Dienst mit geeigneten Transporten nötig.
3. Beide Dienste mit `docker compose -f compose.yaml -f compose.turn.yaml up -d --build` starten. Mit denselben beiden Dateien und `down` wieder entfernen.

Für die Vermittlung erzeugt der Broker zeitlich begrenzte TURN-Zugangsdaten. Das gemeinsame Geheimnis gehört ausschließlich in die Serverkonfiguration.

### Einstellungen

Er bringt beide Seiten zusammen und sieht weder Bild noch Prüfnummer. Davor gehört ein Proxy mit HTTPS und eingeschalteten WebSockets.

| Variable | Wirkung |
| --- | --- |
| `WYRMVEIL_PROXY` | `1`, wenn ein Proxy davor steht. Dann zählt für die Bremse die Adresse aus `X-Forwarded-For` |
| `WYRMVEIL_TURN_URLS` | Adressen eines TURN-Servers wie coturn, durch Leerzeichen getrennt. Nötig, wenn keine direkte Verbindung zustande kommt |
| `WYRMVEIL_TURN_GEHEIMNIS` | Gemeinsames Geheimnis mit dem TURN-Server, mindestens 32 Zeichen |
| `WYRMVEIL_PROFILE` | Ordner für die Einstellungen der App |

## Mehr

[Stand und Prüfungen](docs/STATUS.md) · [Ziel](docs/PLAN.md) · [Technik und Sicherheitsgrenzen](ARCHITEKTUR.md) · [Wahl des Videowegs](docs/RTC.md)

Entwickelt auf Gitea, hier gespiegelt. Lizenz: GPL-3.0-only. Schriften und Symbole stehen unter eigenen freien Lizenzen, siehe `crates/desktop/assets/`.
