# RustDoc — Éditeur WYSIWYG Markdown / Org / AsciiDoc

Éditeur de texte 100 % Rust avec rendu WYSIWYG, écrit avec **egui / eframe** (aucun webview, consommation mémoire minimale).

## Fonctionnalités

- **Édition WYSIWYG** : titres, paragraphes, citations, listes à puces et numérotées, blocs de code, lignes horizontales, gras / italique / souligné / code inline / liens.
- **Trois formats** : Markdown, Org-mode et AsciiDoc, avec conversion à la volée entre formats.
- **Bascule Brut ⇄ WYSIWYG** : bouton dans la barre supérieure (ou via le menu Fichier), le texte source reste synchronisé.
- **Mode sombre** : thème Material 3, bascule ☀ Clair / 🌙 Sombre dans la barre supérieure.
- **Export PDF** : menu Fichier → Exporter PDF (polices embarquées, A4, titres, listes, citations, blocs de code).
- **Raccourcis** : `Ctrl+B` gras, `Ctrl+I` italique, `Ctrl+E` code, `Ctrl+S` enregistrer, `Ctrl+O` ouvrir, `Ctrl+N` nouveau, `Échap` quitter l'édition d'un bloc.
- **Dialogues de fichiers intégrés** : aucune dépendance GTK, ouverture / enregistrement natifs à l'application.

## Build et lancement

```bash
cargo run --release
```

## Tests

```bash
cargo test
```

16 tests couvrent le parsing/sérialisation aller-retour des trois formats, le parsing inline, la manipulation de sélection et l'export PDF réel.

## Limitations connues

- Les tableaux et le texte barré ne sont pas pris en charge (ils sont ignorés ou convertis en texte brut).
- Les liens ne sont pas cliquables dans le rendu WYSIWYG (affichés soulignés, éditables via le bouton 🔗).
- `Ctrl+B`/`Ctrl+I`/`Ctrl+E` ne s'appliquent qu'au bloc ou à l'élément de liste actif.
- Le style AsciiDoc étendu (rôles, ancres, callouts) est réduit aux éléments de base.

## Structure

```
src/
  main.rs    point d'entrée eframe
  app.rs     barre de menu, toolbar, modes, toasts, échantillon
  editor.rs  éditeur WYSIWYG (blocs, focus, raccourcis, galeries de texte)
  model.rs   modèle de document unifié (Doc / Block / Span)
  md.rs      parseur/sérialiseur Markdown (pulldown-cmark)
  org.rs     parseur/sérialiseur Org-mode
  adoc.rs    parseur/sérialiseur AsciiDoc
  inline.rs  styles en ligne par format + MdInlineBuilder
  theme.rs   palettes Material 3 clair/sombre
  fonts.rs   polices Roboto embarquées
  dialogs.rs dialogues de fichiers intégrés
  pdf.rs     export PDF (genpdf)
```
