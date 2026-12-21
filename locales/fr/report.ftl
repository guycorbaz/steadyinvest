# Textes du PDF de l'étude qu'aucun écran ne montre (E03-REQ-118). Le PDF prend tous les autres
# textes dans app.ftl, tels que l'écran les dit. `crates/services/tests/catalogue.rs` vérifie les
# deux langues.

pdf-pair = { $label } : { $value }
pdf-footer = Page { $page } sur { $pages } · imprimée le { $date } · révision { $revision }
pdf-judgment-set = { $judgment } : { $value } (fixé par { $name } le { $date })
pdf-judged-note = * une valeur jugée par un membre
pdf-proposed = (proposé, pas encore jugé)
pdf-proposed-results = Ces chiffres utilisent un BPA estimé haut proposé, que personne n'a encore jugé.
pdf-chart-legend = Bénéfice par action (trait épais, bleu) · Ventes (trait fin, vert) · Cours haut–bas (barres) · Bénéfice par action prévu (pointillés) · Guides de croissance 5–30 % (gris clair, taux en marge droite)
pdf-chart-scale = Échelles logarithmiques, une par série ; l'axe gradué est celui du bénéfice par action.
pdf-chart-guides = Les guides partent du bénéfice par action positif de { $year } et couvrent les { $years } ans de la prévision.
pdf-chart-no-guides = Aucun bénéfice par action positif : pas de guides.
pdf-chart-on-line = La projection part de la droite de tendance en { $year }.
pdf-chart-proposed = Son BPA estimé haut est proposé, pas encore jugé.
pdf-chart-from = La projection part du bénéfice par action de { $year }.
pdf-chart-not-drawn = Pas de projection : le bénéfice par action de { $year } n'est pas positif.
pdf-chart-no-base = Pas de projection : aucune année utilisable.
pdf-average-five = Moyenne 5 ans
pdf-average-fewer = Moyenne sur moins de cinq années connues : A { $a }, B { $b }.
pdf-total = Total
pdf-total-unknown = Total « — » : au moins une année de la période n'a pas le chiffre de la colonne.
pdf-total-undefined = Total « — » : le ratio n'est pas défini pour au moins une année (bénéfice par action, ou cours bas pour H, nul ou négatif).
pdf-total-overflow = Total « — » : la somme dépasse la plage calculable.
pdf-price-in-buy = Le cours { $price } est dans la zone d'achat.
pdf-price-in-hold = Le cours { $price } est dans la zone de conservation.
pdf-price-in-sell = Le cours { $price } est dans la zone de vente.
pdf-price-below = Le cours { $price } est sous le prix bas prévu : prévision à revoir.
pdf-price-above = Le cours { $price } est au-dessus du prix haut prévu.
pdf-price-absent = Il n'y a pas de cours : sa place dans le zonage n'est pas connue.
pdf-bar-price = Cours { $price }
pdf-bar-below = Cours { $price }, sous la plage
pdf-bar-above = Cours { $price }, au-dessus de la plage
pdf-compounded = Les taux annuels sont composés : (haut ÷ cours)^(1/5) − 1.
pdf-annex-title = Chiffres annuels
pdf-annex-sales = Ventes (M)
pdf-annex-pre-tax = Bénéfice av. impôt (M)
pdf-annex-eps = BPA
pdf-annex-high = Cours haut
pdf-annex-low = Cours bas
pdf-annex-dividend = Dividende
pdf-annex-book = Valeur comptable
pdf-tags = ✓ vérifié · ? à revoir · ! suspect, pas encore vérifié · ✎ saisi à la main · sans autre marque : d'EODHD, sans soupçon. Ventes et bénéfice avant impôt en millions.
pdf-typed = Saisis à la main : { $figures }
pdf-axis-billions = Md
pdf-file-name = { $symbol }-etude.pdf
pdf-file-name-plain = etude.pdf
