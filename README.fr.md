# FolioCraft

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Deutsch](README.de.md) · **Français**

**Un éditeur de mise en page gratuit et open source pour les portfolios d’architecture et de design.** Faites glisser images, plans et textes sur la grille de la page, puis exportez tout le portfolio en PDF.

![Redimensionner une image sur la grille, déplacer une cellule de texte, ajouter un plan et exporter en PDF](docs/demo.gif)

[Essayer avec le portfolio d’exemple](#essayer) · [Fonctionnalités](#fonctionnalités) · [Travailler avec l’IA](#travailler-avec-lia)

> **Version encore jeune.** Les menus et le guide d’utilisation sont pour l’instant en coréen, et l’écran affiche encore l’ancien nom, **PAS**. L’outil est développé par une personne qui travaille dans l’architecture, pour de vrais portfolios.

## Fonctionnalités

- **Un écran d’accueil et une fenêtre de nouveau document.** Reprenez votre travail, ouvrez un document récent ou choisissez le format, les marges et le nombre de pages d’un nouveau document.
- **Une mise en page qui reste nette.** Les cellules s’alignent sur la grille quand vous les déplacez. Pour placer un élément librement, réduisez l’aimantation ou désactivez-la.
- **Images, plans, textes et tableaux** sur une même page, avec vos propres styles de cellule et préréglages de couleurs.
- **Une ligne de commande dans l’éditeur**, comme en CAO : sélectionnez une cellule, puis tapez `M` et Entrée pour la déplacer, ou `C` et Entrée pour la copier. Quatre modes de copie sont proposés : simple, au même endroit, à intervalles réguliers ou depuis un point de base. Les raccourcis se modifient dans un fichier texte.
- **Export PDF** avec, par défaut, du vrai texte dans lequel on peut faire une recherche. L’éditeur crée lui-même le PDF, polices incorporées, sans passer par l’impression du navigateur. La fenêtre de sortie suit la page en cours d’édition et peut ajouter des traits de coupe ou réunir plusieurs pages sur une feuille. Cette fonction est nouvelle et n’a pas encore été vérifiée sur un PC Windows. Exportez une page, un projet ou tout le portfolio.
- **Export PowerPoint, InDesign et SVG** (`.pptx`, `.idml`, `.svg`). Les textes y restent modifiables et, dans les fichiers PowerPoint et InDesign, les tableaux restent de vrais tableaux. Les fichiers n’ont été vérifiés pour l’instant que dans LibreOffice et Scribus, pas encore dans PowerPoint, InDesign ou Illustrator. L’import de ces formats n’est pas encore possible.
- **Enregistrement automatique et assemblage.** Les dix derniers enregistrements automatiques sont conservés à part des fichiers que vous enregistrez vous-même. Vous pouvez aussi réunir le document, le PDF, les images, les textes et la liste des polices dans un dossier, ou tout exporter dans un seul fichier HTML.
- **Un éditeur de formes.** Ouvrez une cellule en grand pour tracer des lignes, des formes, des points et des légendes sur un plan ou une photo. La cellule peut être enregistrée en SVG, puis replacée plus tard par glisser-déposer.
- **Des cellules modèles liées.** Enregistrez une cellule comme modèle et utilisez-la sur plusieurs pages. Modifiez une copie, mettez le modèle à jour, et les autres copies suivent. FolioCraft indique d’abord combien d’emplacements vont changer.
- **Des mises en page à partir d’une image.** Ajoutez l’image d’une page qui vous plaît : FolioCraft la découpe en cellules que vous pouvez ajuster, placer ou enregistrer comme préréglage.
- **Des habillages et un thème à vous.** Choisissez l’un des trois habillages fournis, ou donnez à chaque panneau sa couleur, son motif et son image, même animée. Un habillage est un fichier zip que vous pouvez modifier et partager. Seul l’éditeur change, jamais vos pages ni vos PDF.
- **Des panneaux détachables.** Le panneau de droite et la barre d’outils de gauche peuvent s’ouvrir chacun dans leur propre fenêtre, par exemple sur un second écran. Leur position est mémorisée.
- **Vos fichiers restent sur votre ordinateur.** L’éditeur s’ouvre dans le navigateur, mais il ne fonctionne que sur votre propre machine (127.0.0.1). Pas de compte, pas d’envoi de fichiers. La seule exception est la discussion avec l’IA présentée plus bas, qui est facultative et reste désactivée tant que vous ne l’avez pas configurée.

![L’éditeur avec l’habillage fourni « Train du soir »](docs/skin-evening-train.png)

## Travailler avec l’IA

FolioCraft comprend un serveur MCP : une application d’IA comme Claude peut ainsi lire votre document et suggérer des modifications. Par défaut, elles arrivent sous forme de proposition, que vous acceptez ou refusez. Une seule annulation suffit pour revenir sur une proposition acceptée. Une application d’IA peut aussi demander à enregistrer directement, mais pas tant que ce dossier est ouvert dans l’éditeur.

![Une proposition de l’IA, avec les boutons pour accepter ou refuser à côté de la page](docs/ai-proposal.png)

L’éditeur contient aussi un panneau de discussion. Il fonctionne avec votre propre clé API pour Claude et d’autres fournisseurs d’IA, ou avec un modèle installé sur votre ordinateur. Si vous utilisez l’IA d’un fournisseur, les textes et images nécessaires de la page lui sont envoyés, et l’éditeur vous en avertit d’abord. Sous Windows, les clés API sont conservées dans le Gestionnaire d’identification de Windows, et non dans le document ou le dossier des réglages.

[Compilez d’abord le programme](#essayer), puis indiquez cette commande comme serveur MCP dans votre application d’IA :

```sh
/full/path/to/FolioCraft/target/release/pas mcp --폴더 /full/path/to/FolioCraft/examples/sample-portfolio
```

`--폴더` signifie « dossier ». Pour l’instant, la commande `mcp` n’accepte que cette forme coréenne.

Vous pouvez aussi verrouiller une cellule dans l’éditeur. La commande `pas` et les applications d’IA connectées ne peuvent alors ni la modifier ni la déverrouiller. Les légendes remplies à partir des informations communes du projet peuvent toutefois encore changer. Si vous connectez une application d’IA, celle-ci peut transmettre ce qu’elle lit à son propre service.

## Essayer

Il n’existe pas encore de version prête à télécharger : il faut compiler le programme une fois. Vous avez besoin de [Rust](https://rustup.rs) et de Chrome, Edge ou Chromium.

```sh
git clone https://github.com/nators-app/FolioCraft
cd FolioCraft
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.100 --locked
NOOPT=1 ./build_wasm.sh        # l’éditeur
cargo build --release          # les programmes

./target/release/pas_web --folder examples/sample-portfolio
```

Sous Windows, lancez `build_wasm.sh` depuis Git Bash. Si aucune fenêtre ne s’ouvre, allez à l’adresse `http://127.0.0.1:…` affichée.

Le portfolio d’exemple présente trois projets inventés. Cliquez sur **01 Harbor**, puis sur **칸** (cellules) dans la barre d’outils, et commencez à déplacer les éléments.

Pour exporter en ligne de commande, ouvrez un second terminal dans le dossier FolioCraft et lancez :

```sh
cd examples/sample-portfolio
../../target/release/pas export "10_배치표 내보내기/sample.pas.json" --pdf sample.pdf
```

Cette commande utilise Chrome, Edge ou Chromium en arrière-plan pour mettre les pages en place, puis FolioCraft crée lui-même le PDF. Elle ne passe par l’impression du navigateur qu’en cas d’échec.

Le programme est surtout utilisé sous Windows. Les étapes ci-dessus ont aussi été vérifiées sous Linux. Il n’a pas encore été testé sous macOS.

Pour alléger le fichier de l’éditeur, installez `binaryen` avec npm et lancez `WASM_OPT=/path/to/wasm-opt ./build_wasm.sh` à la place de la ligne `NOOPT=1`.

## Structure du code

Tout est écrit en Rust. `core` contient le modèle de document et les commandes, `sian` est l’éditeur compilé en WebAssembly, et `src` regroupe le serveur local (`pas_web`) ainsi que la ligne de commande et le serveur MCP (`pas`). L’éditeur, la ligne de commande et les outils d’IA partagent les mêmes commandes. Les tests du cœur se lancent avec `cargo test -p pas_core`.

Le [guide d’utilisation](v9/사용법.md) est en coréen. Questions, signalements de bugs et aide à la traduction sont les bienvenus dans les [Issues](https://github.com/nators-app/FolioCraft/issues). Si FolioCraft vous paraît utile, une étoile aide d’autres personnes à le découvrir.

## Licence

[Apache License 2.0](LICENSE). Vous pouvez utiliser, modifier, partager et vendre ce logiciel. Si vous le distribuez, joignez la licence, conservez les mentions de droit d’auteur et l’attribution figurant dans [NOTICE](NOTICE), et indiquez les fichiers que vous avez modifiés. Ceci est un résumé ; seul le texte de LICENSE fait foi. La licence n’accorde aucun droit sur le nom FolioCraft, sauf pour indiquer l’origine du logiciel.

La police Pretendard fournie est sous [SIL Open Font License 1.1](v9/글꼴/LICENSE-Pretendard.txt). Le moteur de recherche intégré, cartea-find, est sous [licence MIT](cartea/LICENSE). Les bibliothèques Rust téléchargées à la compilation conservent leurs propres licences.
