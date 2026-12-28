# Wyrmveil · Fernhilfe mit Einmalcode

> **In Arbeit, noch nicht benutzbar.** Es gibt noch keine App und keine Version zum Herunterladen, und die Sicherheit ist nicht unabhängig geprüft. Dieser Text beschreibt das Ziel, den wirklichen Stand zeigt [docs/STATUS.md](docs/STATUS.md).

**Planungsstand für Claude · kein ausführbares Produkt.** Ziel ist eine native Rust-App mit zwei Rollen und einem selbst betreibbaren Vermittlungsserver. Eine Person ruft an, nennt ihren Code, prüft die Gegenstelle und entscheidet selbst, was der Helfer sehen und bedienen darf. Weder WyrmLink noch Wyrmchime sind Voraussetzung.

## So fühlt sich eine Sitzung an

1. **Hilfe erhalten** zeigt „Dein Code“, etwa `4821 7093 1650` (Beispiel), Kopieren, Restzeit und „Neu erzeugen“. Kein Mitschnitt, kein Bildschirmzugriff beim Start. **Hilfe geben** bietet ein einziges Eingabefeld, das Leerzeichen und Einfügen versteht. Beide sehen den gewählten Servernamen.
2. Nach der Kopplung zeigt der Helfer einen Prüfwert an und liest ihn am Telefon vor. Der Gastgeber gibt ihn lokal ein, wählt Fenster oder Bildschirm und sieht eine lokale Vorschau. „Nur ansehen“ startet die Übertragung. Namen sind selbst angegeben und entsprechend zu kennzeichnen.
3. Der Helfer kann „Steuerung anfragen“. Nur der Gastgeber schaltet Maus und Tastatur separat frei. Sichtbare, immer erreichbare Leiste am Zielgerät mit Name, Dauer, Berechtigung, **Privatpause** und **Beenden**. Im Kompaktmodus bleiben Pause und Stopp sichtbar. Beim Helfer zeigt eine schmale Leiste Skalierung, Qualität, Direkt/Relay, Verzögerung und Rechte.
4. **Installation begleiten** beendet Eingaberechte und schaltet das Bild beim Helfer auf eine neutrale Fläche. Der lokale Benutzer wählt und startet das Installationsprogramm, authentifiziert sich ggf. mit einem separaten Administratorkonto im Systemdialog und setzt die Ansicht bewusst fort. Keine Rückkehr zur Steuerung ohne neue Erlaubnis.
5. Beim Beenden verschwinden Bild und Code. Beide sehen Dauer und gewährte Rechte. Ein erneuter Versuch beginnt mit neuem Code.

Visuell an Wyrmchime anlehnen. Graphit, helle Schrift, violetter Schleier als Symbol, Türkis für aktive Ansicht, Bernstein für Steuerung, Rot für Stopp. Zustände zusätzlich mit Text und Form vermitteln. Helle Variante, deutsche und englische Texte, Tastaturbedienung und 200 % Skalierung einplanen.

## Was „als Admin“ hier bedeutet

V1 deckt betreute Installationen bei anwesendem Benutzer ab. Der Helfer kann Programme im normalen Benutzerkontext bedienen. Das ist weitreichender Zugriff auf Dateien und Anwendungen, darauf vor Zustimmung hinweisen. Für UAC, macOS-Autorisierung und polkit bleibt die Anmeldung lokal. Kein Passwortfeld in Wyrmveil, kein Shell-Kanal, kein Dienst mit dauerhaften Administratorrechten, keine Fernentsperrung.

**Offener Bedarf für verwaltete Geräte** ist eine Installation durch einen entfernten Administrator ohne lokale Passworteingabe. Als eigene Ausbaustufe einen angebundenen, bereits eingerichteten Geräteverwaltungsdienst prüfen. Administrator mit MFA meldet sich dort an, wählt ein zugelassenes Paket und ein verwaltetes Gerät. Lokal Paket, Herausgeber und Vorgang anzeigen und bestätigen. Nur Status zurückliefern. Vor Umsetzung Anbieter, Organisationsrechte, Audit und Rücknahme separat abnehmen. Auf privaten Geräten ohne Geräteverwaltung bleibt der lokale Weg.

## Übergabe

[Implementierungsauftrag und Abnahme](CLAUDE.md) · [Technik und Sicherheitsgrenzen](ARCHITEKTUR.md)
