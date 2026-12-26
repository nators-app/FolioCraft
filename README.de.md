# FolioCraft

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · **Deutsch** · [Français](README.fr.md)

**Ein kostenloser, quelloffener Layout-Editor für Architektur- und Designportfolios.** Ziehen Sie Bilder, Zeichnungen und Texte auf einem Seitenraster an ihren Platz und exportieren Sie das ganze Portfolio als PDF.

![Ein Bild am Raster vergrößern, eine Textzelle verschieben, eine Zeichnung einfügen und als PDF exportieren](docs/demo.gif)

[Mit dem Beispielportfolio ausprobieren](#ausprobieren) · [Funktionen](#funktionen) · [Arbeiten mit KI](#arbeiten-mit-ki)

> **Frühe Version.** Menüs und Benutzerhandbuch gibt es vorerst nur auf Koreanisch, und in der Oberfläche steht noch der alte Name **PAS**. Entwickelt wird das Programm von jemandem aus der Architektur, für die Arbeit an echten Portfolios.

## Funktionen

- **Startbildschirm und Fenster für neue Dokumente.** Arbeiten Sie dort weiter, wo Sie aufgehört haben, öffnen Sie ein zuletzt verwendetes Dokument oder legen Sie für ein neues Seitengröße, Ränder und Seitenzahl fest.
- **Rasterlayout, das ordentlich bleibt.** Zellen rasten beim Ziehen am Seitenraster ein. Wer etwas frei platzieren möchte, schwächt das Einrasten ab oder schaltet es aus.
- **Bilder, Zeichnungen, Texte und Tabellen** auf einer Seite, mit eigenen Zellstilen und Farbvorgaben.
- **Eine Befehlszeile im Editor**, wie in CAD: Zelle auswählen, dann `M` und Enter zum Verschieben oder `C` und Enter zum Kopieren. Dabei gibt es vier Arten: einfach, an derselben Stelle, in gleichen Abständen oder von einem Basispunkt aus. Die Kürzel lassen sich in einer Textdatei ändern.
- **PDF-Export**, standardmäßig mit echtem, durchsuchbarem Text. Der Editor schreibt das PDF selbst, mit eingebetteten Schriften und ohne Umweg über den Druck im Browser. Das Ausgabefenster richtet sich nach der Seite, die Sie bearbeiten, und kann Schnittmarken setzen oder mehrere Seiten auf ein Blatt bringen. Diese Funktion ist neu und auf einem Windows-PC noch nicht geprüft. Exportieren Sie eine Seite, ein Projekt oder das ganze Portfolio.
- **Export für PowerPoint, InDesign und SVG** (`.pptx`, `.idml`, `.svg`). Texte bleiben dort bearbeitbar, und in PowerPoint- und InDesign-Dateien bleiben Tabellen echte Tabellen. Geprüft wurden die Dateien bisher nur in LibreOffice und Scribus, noch nicht in PowerPoint, InDesign oder Illustrator. Ein Import dieser Formate ist noch nicht möglich.
- **Automatisches Speichern und Verpacken.** Die letzten zehn automatischen Sicherungen liegen getrennt von den Dateien, die Sie selbst speichern. Dokument, PDF, Bilder, Texte und Schriftenliste lassen sich in einem Ordner sammeln, oder Sie exportieren alles als eine einzige HTML-Datei.
- **Ein Formeneditor.** Öffnen Sie eine einzelne Zelle in einem großen Fenster und zeichnen Sie Linien, Formen, Punkte und Hinweistexte über einen Plan oder ein Foto. Die Zelle lässt sich als SVG-Datei speichern und später wieder hineinziehen.
- **Verknüpfte Zellvorlagen.** Speichern Sie eine Zelle als Vorlage und verwenden Sie sie auf vielen Seiten. Ändern Sie eine Kopie und übernehmen Sie das in die Vorlage, ziehen die anderen Kopien nach. Vorher sehen Sie, wie viele Stellen sich ändern.
- **Layouts aus einem Bild.** Fügen Sie das Bild einer Seite ein, die Ihnen gefällt, und FolioCraft teilt es in Zellen auf. Diese können Sie anpassen, platzieren oder als Vorlage speichern.
- **Skins und eigene Designs.** Wählen Sie einen von drei mitgelieferten Skins oder geben Sie jedem Bedienfeld eigene Farben, Muster und Bilder, auch bewegte. Ein Skin ist eine ZIP-Datei, die Sie bearbeiten und weitergeben können. Das ändert nur den Editor, nicht Ihre Seiten oder PDFs.
- **Abtrennbare Bedienfelder.** Das rechte Bedienfeld und die linke Werkzeugleiste lassen sich jeweils in einem eigenen Fenster öffnen, etwa für einen zweiten Monitor. Ihre Position bleibt gespeichert.
- **Ihre Dateien bleiben auf Ihrem Rechner.** Der Editor öffnet sich im Browser, läuft aber nur auf Ihrem eigenen Rechner (127.0.0.1). Es gibt kein Konto und keinen Upload. Die einzige Ausnahme ist der optionale KI-Chat weiter unten. Er bleibt ausgeschaltet, bis Sie ihn einrichten.

![Der Editor mit dem mitgelieferten Skin „Abendzug“](docs/skin-evening-train.png)

## Arbeiten mit KI

FolioCraft enthält einen MCP-Server. Damit kann eine KI-App wie Claude Ihr Dokument lesen und Änderungen vorschlagen. Standardmäßig kommen diese als Vorschlag an, den Sie annehmen oder verwerfen. Ein angenommener Vorschlag lässt sich mit einem einzigen Rückgängig-Schritt zurücknehmen. Eine KI-App kann auch direktes Speichern anfordern, aber nicht, solange der Ordner im Editor geöffnet ist.

![Ein KI-Vorschlag mit Schaltflächen zum Annehmen und Verwerfen neben der Seite](docs/ai-proposal.png)

Auch im Editor selbst gibt es einen Chat. Er arbeitet mit Ihrem eigenen API-Schlüssel für Claude und andere KI-Anbieter oder mit einem Modell auf Ihrem Rechner. Wenn Sie die KI eines Anbieters nutzen, werden die benötigten Texte und Bilder der Seite an diesen Anbieter gesendet. Der Editor weist Sie vorher darauf hin. Unter Windows liegen API-Schlüssel in der Windows-Anmeldeinformationsverwaltung, nicht im Dokument oder im Einstellungsordner.

[Bauen Sie das Programm zuerst](#ausprobieren) und tragen Sie dann diesen Befehl als MCP-Server in Ihrer KI-App ein:

```sh
/full/path/to/FolioCraft/target/release/pas mcp --폴더 /full/path/to/FolioCraft/examples/sample-portfolio
```

`--폴더` bedeutet „Ordner“. Der Befehl `mcp` versteht vorerst nur die koreanische Schreibweise.

Sie können Zellen im Editor auch sperren. Der Befehl `pas` und verbundene KI-Apps können sie dann weder bearbeiten noch entsperren. Bildunterschriften, die aus gemeinsamen Projektangaben gefüllt werden, können sich trotzdem ändern. Wenn Sie eine KI-App anbinden, kann diese die gelesenen Inhalte an ihren eigenen Dienst senden.

## Ausprobieren

Einen fertigen Download gibt es noch nicht, Sie müssen das Programm also einmal selbst bauen. Dafür brauchen Sie [Rust](https://rustup.rs) und Chrome, Edge oder Chromium.

```sh
git clone https://github.com/nators-app/FolioCraft
cd FolioCraft
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
NOOPT=1 ./build_wasm.sh        # der Editor
cargo build --release          # die Programme

./target/release/pas_web --folder examples/sample-portfolio
```

Unter Windows führen Sie `build_wasm.sh` in Git Bash aus. Falls sich kein Fenster öffnet, rufen Sie die ausgegebene Adresse `http://127.0.0.1:…` auf.

Das Beispielportfolio zeigt drei erfundene Projekte. Klicken Sie auf **01 Harbor**, dann in der Werkzeugleiste auf **칸** (Zellen), und ziehen Sie los.

Für den Export über die Befehlszeile öffnen Sie ein zweites Terminal im Ordner FolioCraft und führen Folgendes aus:

```sh
cd examples/sample-portfolio
../../target/release/pas export "10_배치표 내보내기/sample.pas.json" --pdf sample.pdf
```

Dieser Befehl nutzt im Hintergrund Chrome, Edge oder Chromium, um die Seiten aufzubauen. Das PDF schreibt FolioCraft selbst. Nur wenn das fehlschlägt, wird über den Browser gedruckt.

Genutzt wird das Programm hauptsächlich unter Windows. Die Schritte oben wurden auch unter Linux geprüft. Unter macOS ist es noch nicht getestet.

Für eine kleinere Editor-Datei installieren Sie `binaryen` über npm und führen statt der Zeile mit `NOOPT=1` den Befehl `WASM_OPT=/path/to/wasm-opt ./build_wasm.sh` aus.

## Aufbau

Alles ist in Rust geschrieben. `core` enthält das Dokumentmodell und die Befehle, `sian` ist der nach WebAssembly kompilierte Editor, und in `src` liegen der lokale Server (`pas_web`) sowie Befehlszeile und MCP-Server (`pas`). Editor, Befehlszeile und KI-Werkzeuge nutzen dieselben Befehle. Die Kerntests starten Sie mit `cargo test -p pas_core`.

Das [Benutzerhandbuch](v9/사용법.md) ist auf Koreanisch. Fragen, Fehlerberichte und Hilfe beim Übersetzen sind unter [Issues](https://github.com/nators-app/FolioCraft/issues) willkommen. Wenn Sie FolioCraft nützlich finden, hilft ein Stern anderen, es zu entdecken.

## Lizenz

[Apache License 2.0](LICENSE). Sie dürfen das Programm nutzen, ändern, weitergeben und verkaufen. Wenn Sie es weitergeben, legen Sie die Lizenz bei, behalten Sie die Urheberrechtshinweise und die Herkunftsangabe in [NOTICE](NOTICE) bei und geben Sie an, welche Dateien Sie geändert haben. Dies ist eine Zusammenfassung, maßgeblich ist der Text in LICENSE. Rechte am Namen FolioCraft sind nicht enthalten, außer um die Herkunft der Software anzugeben.

Die mitgelieferte Schrift Pretendard steht unter der [SIL Open Font License 1.1](v9/글꼴/LICENSE-Pretendard.txt). Die eingebaute Suche cartea-find steht unter der [MIT-Lizenz](cartea/LICENSE). Rust-Bibliotheken, die beim Bauen heruntergeladen werden, behalten ihre eigenen Lizenzen.
