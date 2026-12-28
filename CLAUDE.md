# Arbeitsauftrag · Wyrmveil

Lies docs/PLAN.md und ARCHITEKTUR.md. Arbeite nur in diesem Projekt, ../tailremote und ../wyrmchime sind Referenzen. Beginne mit V0 und V1. Ziel des ersten Durchlaufs ist eine echte, ausdrücklich freigegebene Nur-Ansicht zwischen zwei Testgeräten. Vor jedem nächsten Schritt Ergebnisse, reproduzierbare Befehle und offene Plattformfragen in docs/STATUS.md festhalten. Nur in autorisierten Testumgebungen arbeiten.

## Reihenfolge und Abnahme

- [ ] **V0 · Machbarkeit.** Rust-Workspace und CI für Windows, macOS und Linux. TailRTC-Sender lokal messen. Gewählten RTC-Stack mit synthetischem Testbild direkt und per erzwungenem TURN testen. Zugriff auf tatsächlich verifizierte Fingerprints, Hardware- und Softwarepfade sowie Plattformlizenzen nachweisen. Entscheidung in docs/RTC.md festhalten. Ohne sichere Bindung der Gegenstelle keine echte Bildschirmfreigabe.
- [ ] **V1 · Nur ansehen.** Broker und coturn per Docker Compose, zwei native Clients, Einmalcode, unabhängige Gegenstellenprüfung, Vorschau, Freigabe und Stopp. Vor Freigabe null Bild- oder Audiodaten am Empfänger. Ungültiger Code, paralleler Verbrauch, Ablauf, Abbruch, vertauschte Fingerprints und erneute Kopplung mit altem Code sind negative Integrationstests. Im Nur-Ansicht-Modus Eingaben auch bei manipuliertem Client ignorieren.
- [ ] **V2 · Steuerung.** Erst nach lokaler Freigabe. Mapping für verschiedene DPI, negative Monitorpositionen, deutsche und englische Tastaturen, Scrollen und gehaltene Tasten prüfen. Alte Events nach Widerruf und Fernklicks auf Freigaben müssen wirkungslos bleiben. Zielwert lokaler Stopp unter 250 ms, unabhängig vom Netzwerk. Bei fehlender Plattformfunktion sichtbar auf Ansicht beschränken.
- [ ] **V3 · Installation begleiten.** An Testgeräten mit Standardkonto und separatem lokalen Administrator eine harmlose Testinstallation durchführen und abbrechen. Während Privatpause keine neuen Medien oder Eingaben, keine Anmeldedaten im Protokoll. Nach Rückkehr ausschließlich Ansicht. UAC, macOS und polkit einzeln dokumentieren. Fernadministration über Geräteverwaltung ist ein eigener Folgeauftrag.
- [ ] **V4 · Qualität.** Profile Text, Automatisch und Bewegung. Erst 720p bei 15 fps, dann 1080p bei 30 fps. Unveränderten Desktop sparsam senden, Eingaben priorisieren. Mit reproduzierbarem Scrolltest und Standbild Bitrate, Frameverluste, CPU/GPU und Bildlatenz p50/p95 messen. Zielwerte unter 200 kbit/s für ruhenden Desktop ohne Ton nach 10 s und unter 200 ms p95 Bildlatenz im LAN. Unter 3 % Verlust, 80 ms RTT und 2 Mbit/s muss Stopp bedienbar bleiben. Optionales Systemaudio erst danach.
- [ ] **V5 · Beta.** Alle neun Kombinationen von Host und Helfer auf realen Systemen testen, Linux Wayland und X11 getrennt ausweisen. Zwei Stunden Dauerlauf, Rechteentzug, Monitorwechsel, Netzabbruch, Sperre und Neustart prüfen. Keine automatische Wiederverbindung mit Steuerungsrecht. Zwischenablage, Dateiübertragung und Browserclient bleiben getrennte Folgeaufträge.

Keine Abhängigkeit von WyrmLink oder Wyrmchime einbauen. Eine spätere Einladung aus Wyrmchime überspringt keinen Freigabeschritt.

## Lieferumfang vor öffentlicher Freigabe

- [ ] Unit- und Integrationstests, Protokoll-Fuzztests, cargo fmt --check, cargo clippy mit Warnungen als Fehler, cargo test --workspace, Abhängigkeits- und Lizenzprüfung, versionierte Lockdatei.
- [ ] Dockerfile, compose.yaml, .env.example ohne Geheimnisse, dokumentierte Ports, Zertifikatserneuerung, Updates und Rollback auf frischer Maschine erproben. Keine automatische Veröffentlichung.
- [ ] Signierte Windows- und macOS-Pakete, macOS-Notarisierung, Linux-Paket mit prüfbarer Signatur. Deinstallation und Update von vorheriger Version testen. Keine Signaturschlüssel im Repository.
- [ ] Bedienungshilfe, Bedrohungsmodell, Datenschutz, SECURITY.md und unabhängige Sicherheitsprüfung vor öffentlicher Freigabe. Keine vertraulichen Inhalte in Diagnosen. Ungetestete Plattformen und verfehlte Zielwerte im Abnahmebericht ausweisen.
