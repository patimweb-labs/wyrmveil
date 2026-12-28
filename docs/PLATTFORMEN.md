# Bildschirmfreigabe und Steuerung

Die Person am Zielgerät entscheidet zuerst über die Quelle, sieht eine Vorschau und startet die Bildübertragung. Erst „Steuerung erlauben“ gibt Maus und Tastatur anhand der beiden Schalter frei. Das bleibt eine separate Entscheidung, auch nach einer Systemfreigabe. Einzelfenster sind immer nur zur Ansicht. Vor vertraulichen Eingaben pausieren.

## Linux

**Wayland** bietet zwei Wege. Für „Nur ansehen“ bleibt die Systemauswahl von libwebrtc erhalten. Für „Bildschirm mit Steuerungsoption“ müssen das [RemoteDesktop-Portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html), ScreenCast und PipeWire zusammenarbeiten. Der Desktop muss einen einzelnen Monitor mit logischer Größe, Quellentyp und beiden Eingabegeräten bestätigen. Die App fordert keine dauerhafte Berechtigung an. Kein Ausweichen auf XTest bei fehlender Portalunterstützung.

Zusätzlich braucht der zweite Weg GStreamer mit gst-launch-1.0, pipewiresrc, queue, videoconvert, videoscale und fdsink. Die Aufnahme läuft über den vom Portal gelieferten Dateideskriptor. Fehlt die Vorschau, die installierten Elemente mit gst-inspect-1.0 prüfen. Auf einem Desktop ohne die benötigten Portalmethoden nur die Ansichtsoption verwenden. Beim Wechsel der Auflösung oder Monitoranordnung die Quelle neu auswählen.

Die Leiste „Dein Helfer steuert mit“ kann unter Wayland hinter anderen Fenstern liegen, weil Programme sich dort nicht selbst nach vorn setzen dürfen. Stoppen geht dann im Hauptfenster.

**X11** nutzt bei ganzen Monitoren weiterhin XTest. Der automatisierte Maustest darf nur auf einem separaten Testdisplay laufen.

## macOS

Für ein einzelnes Fenster oder reine Ansicht die Systemauswahl verwenden. Für die Steuerungsoption unterstützt diese Version den Hauptbildschirm. Die lokale Person muss die Bildschirmaufnahme und bei der ersten Steuerungsfreigabe die [Bedienungshilfen](https://support.apple.com/guide/mac-help/allow-accessibility-apps-to-access-your-mac-mh43185/mac) erlauben. Die Positionsberechnung nutzt die logischen Bildschirmmaße. Nach einem Wechsel des Hauptbildschirms die Sitzung neu starten.

## Windows

Einen ganzen Bildschirm auswählen. Die Steuerung läuft mit den Rechten des angemeldeten Benutzers über [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput). Geschützte Systemdialoge und höher privilegierte Fenster bleiben der Person vor Ort vorbehalten. Bei blockierten oder unvollständigen Eingaben bricht der Eingabearbeiter ab. Keine automatische Rechteerhöhung.

## Lokaler Test mit KDE Wayland

Ein temporärer Test mit zwei Wyrmveil-Clients und einem lokalen Vermittler nutzte das echte Portal auf einem Monitor mit 2560 × 1440 logischen Punkten. Vor Freigabe hatte der Empfänger keine Bildspur. Danach dekodierte er 1920 × 1080 Pixel. Das Portal bestätigte drei absolute Mausbewegungen. Es wurden weder Klicks noch Tastendrücke gesendet.

Beim ersten Lauf erhielt die Helferseite den Pausenzustand kurz vor dem Entzug der Rechte. Jetzt löscht sie die Berechtigungen direkt beim Pausensignal. Der zweite Lauf bestätigte Pause ohne Bildspur und Steuerungsrechte sowie das Sitzungsende. Der Test `the_helper_controls_only_while_allowed` prüft diesen Pausenzustand künftig im regulären Testlauf.

## Abnahme vor einem Release

- [x] Linux-Build, Sprachprüfung, Sitzungstests und X11-Maustest auf virtuellem Display.
- [x] Nativer Fensterstart und Bildausgabe unter isoliertem KWin Wayland. Ungültige Monitorgröße und fehlender Portalbus sind getrennt getestet.
- [x] Isolierte Rust-Typprüfung der Eingabemodule für macOS ARM64 und Windows x64. Auf dem Linux-Buildhost fehlen die nativen C++-Standardbibliotheken für die vollständigen Zielbuilds.
- [ ] Native Builds und Tests auf macOS und Windows aus der CI bestätigen.
- [ ] Auf KDE und GNOME getrennt die Portaldialoge zulassen, abbrechen und während einer Sitzung widerrufen. Vorschau, Bildempfang und Eingaben auf zwei Geräten prüfen.
- [ ] Auf macOS Retina, abgelehnte Systemrechte, erneute Freigabe und Hauptbildschirmwechsel prüfen. Auf Windows verschiedene DPI-Werte, links angeordneten Monitor und geschützte Dialoge prüfen.
- [ ] Je Zielgerät nur Maus, nur Tastatur und beide zusammen erproben. Ziehen, Scrollen, Sonderzeichen und Abkürzungen testen. Bei Pause, Stopp oder Netzverlust dürfen alte Aktionen nach der erneuten Freigabe nicht ausgeführt werden.
