# RTC-Stack: libwebrtc

**Entscheidung, 28.12.2026:** `libwebrtc` 0.5.2, die Rust-Anbindung von LiveKit an Googles WebRTC. Apache-2.0, WebRTC selbst BSD-3-Clause.

## Gemessen und geprüft

Synthetisches Bild, 1280 × 720, 15 Bilder je Sekunde, VP8 in Software (libvpx). Beide Seiten liefen auf demselben Linux-Rechner, das ersetzt keine Messung zwischen echten Geräten.

| Prüfung | Direkt | Nur über TURN (coturn) |
| --- | --- | --- |
| Bildlatenz ohne Aufnahme und Anzeige | Median 14 bis 24 ms | Median 20 bis 24 ms |
| Vor der Freigabe | 0 Pakete, 0 Bilder | 0 Pakete, 0 Bilder |
| Nach dem Verbergen | kein neuer Bildinhalt | kein neuer Bildinhalt |

- **Fingerprints:** Beide Seiten lesen die Zertifikate aus der fertigen DTLS-Verbindung, nicht aus dem SDP. Verbindet ein manipulierter Vermittler beide mit sich selbst, unterscheiden sich die Werte. Ändert er nur den Fingerprint im SDP, kommt keine Verbindung zustande.
- **Freigabe:** Der Platz für das Bild wird beim Verbinden vereinbart, bleibt aber leer. Freigeben und Verbergen brauchen keine neue Aushandlung über den Vermittler.
- **Nach dem Verbergen** sendet WebRTC noch etwa zwei Sekunden Fülldaten und Wiederholungen schon gezeigter Pakete, um die Bandbreite zu messen. Der Test vergleicht deshalb Bildinhalt und dekodierte Bilder, nicht Pakete. Soll wirklich nichts mehr fließen, muss die Verbindung enden.

## Bekannter Fehler

`RtpSender::set_track(None)` stürzt in 0.5.2 ab (Nullzeiger in `webrtc-sys`). Wir verwenden `remove_track`.

## Verworfen

- **TailRTC:** nur Sender, kein TURN. Der in V0 verlangte Messvergleich fehlt noch.
- **str0m:** gute Kontrolle, aber TURN-Client, Kodierer und Bildschirmaufnahme müssten wir selbst ergänzen.
- **webrtc-rs:** hat TURN, aber keine Kodierer und keine Aufnahme. Nicht praktisch verglichen.

## Offen

- Der Bau lädt fertige WebRTC-Bibliotheken von GitHub. Ob Prüfsummen kontrolliert werden, ist noch nachzusehen.
- Hardware-Kodierer, Windows und macOS, H.264-Patentlage. Bis dahin bleibt es bei VP8.
