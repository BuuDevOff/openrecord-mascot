# Guide d'utilisation

[English](guide.md)

## L'ajouter à une scène

Installez le plugin depuis le Marketplace d'OpenRecord et activez-le. Dans
Production, choisissez **Ajouter une source > Plugin** puis **OR Mascot** dans
le menu de la source. Le même menu contient les réglages. Ajoutez la source
plusieurs fois pour avoir plusieurs mascottes : chacune a ses réglages.

OpenRecord demande trois permissions :

| Permission | Pourquoi |
|---|---|
| afficher des images | la mascotte en est une |
| savoir ce que vous faites avec le clavier, la souris et les manettes | pour bouger avec vous |
| afficher des notifications | pour dire pourquoi un skin à vous ne peut pas servir |

## Ce qu'elle fait

- **Clavier** : la main de ce côté appuie sur une touche. La barre d'espace est
  pour chaque main à son tour.
- **Souris** : la main droite va sur la souris, la déplace, clique et tourne la
  molette. Elle revient quand vous tapez du côté droit.
- **Manette** : les deux mains prennent la manette, avec ses sticks et ses
  boutons.
- **Repos** : elle cligne des yeux de temps en temps. Après une minute sans
  rien, elle s'endort, et la touche suivante la réveille.

## Réglages

| Réglage | Ce qu'il change |
|---|---|
| Mascotte | Flicker le papillon de nuit, Reel le magnétophone, ou votre propre skin |
| Fichier du skin | votre skin, un zip : voir [Make a skin](skins.md) (en anglais) |
| Taille de l'image | 300, 450 ou 900 pixels de haut. Prenez plus grand seulement si la mascotte est floue dans votre scène : elle coûte plus quand elle bouge |
| Miroir | retourne l'image de gauche à droite, souris comprise |
| Mains sur le clavier | quelle main répond à quel côté. « Main gauche, la droite sur la souris » est pour les jeux |
| Vitesse des mouvements | de deux fois moins vite à deux fois plus vite |
| S'endort après | en secondes, 0 pour jamais |
| Cligne des yeux | désactivé, rien n'est dessiné tant que vous ne faites rien |
| Suivre le clavier, la souris, les manettes | désactivé, OpenRecord n'en dit rien au plugin, sauf si une autre mascotte le suit |
| Vos propres couleurs | le corps, les détails et le bureau |

## Vos touches

Le plugin ne garde aucune touche. Dès qu'OpenRecord lui en dit une, elle devient
« côté gauche », « côté droit » ou « barre d'espace », et seul le nombre de
touches tenues reste en mémoire. Rien n'est écrit sur le disque ni envoyé, et
l'image ne montre pas quelle touche c'était : celle qui s'allume est choisie
d'après le compte.

Quand OpenRecord cache vos touches, la mascotte lâche tout et se repose.

## Quand quelque chose ne va pas

- **Elle ne bouge pas** : regardez les permissions du plugin dans le
  Marketplace, et les trois réglages « Suivre ».
- **Votre skin n'est pas affiché** : une notification dit pourquoi. Flicker est
  affiché à la place.
