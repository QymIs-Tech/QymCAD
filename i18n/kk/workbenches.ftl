### The words the Sketch, Part and Assembly workbenches name and the other files of this folder do not hold.

## qymcad-sketch

# A name the Sketch workbench declares is not a valid one: a fault of the program, shown when the workbench list is built.
# The name of a diameter or a radius dimension in the list of constraints.
con-name-diameter = Диаметр
con-name-radius = Радиус
# Angle dimension: the way of measuring next to "by 3 points".
sk-angle-two-lines = 2 сызық арқылы
# Angle dimension by 3 points: after point A, then after the vertex.
sk-angle-pick-vertex = A нүктесі таңдалды — бұрыштың төбесін шертіңіз
sk-angle-pick-end = Төбе таңдалды — C нүктесін шертіңіз
# Paste with nothing copied.
sk-paste-nothing-held = Кірістіретін ештеңе жоқ: алдымен эскиз геометриясын көшіріңіз
# Linear pattern: the switch that adds a second row direction.
sk-pattern-second-direction = Екінші бағыт
sk-pattern-along-line = Түзу бойымен
sk-pattern-pick-line = Бағыт үшін түзуді таңдаңыз
sk-path-pick = Жолды шертіңіз: қисықты және оған жалғасқан әр қисықты
sk-path-fill-whole = Бүкіл жол
sk-path-fill-spacing = Қадам
sk-path-turn = Жол бойымен бұру
# The caption of a dimension drawn on the sheet: a length, a radius, a diameter, an angle, a gap between the edges of
# two circles; a reference dimension shows its caption in brackets.
sk-dim-caption-length = { $value }
sk-dim-caption-radius = R{ $value }
sk-dim-caption-diameter = Ø{ $value }
sk-dim-caption-angle = { $value }°
sk-dim-caption-edge = T { $value }
sk-dim-caption-reference = ({ $caption })
sk-dim-caption-led = { $lead } = { $caption }

## qymcad-part

# The ask of a slot that takes a body (mirror, patterns, move).
part-pick-body = Денені таңдаңыз
part-pick-features = Немесе оларды денеде қайталау үшін ағаштағы элементтерді көрсетіңіз
# A pick on a part other than the one being edited (pattern edge, revolve axis, datum).
part-element-other-part = Бұл басқа бөлшекке тиесілі. Өзгертіліп жатқан бөлшектің қырын, бетін не төбесін таңдаңыз
# A fillet, chamfer or other finish holds elements of one body only.
part-pick-other-body = Бұл басқа денеде. Бұрын таңдалғандармен бір денедегі қырларды не беттерді таңдаңыз
# Linear pattern: switches, the direction choices and the edge ask.
part-array-second = Екінші бағыт
part-array-third = Үшінші бағыт
part-along-edge = Қыр
part-array-pick-edge = Қадам бойымен жүретін қырды таңдаңыз
msg-up-to-faces-one-body = Shift тек бір дененің беттерін және тек «Бетке дейін» режимінде қосады; қарапайым шерту басқа нысананы таңдайды
# Extrude: the extent that ends at a face, and its ask.
cmd-to-face = Бетке дейін
cmd-along-face = Бет бойымен
cmd-walls = Қабырғалар
cmd-walls-straight = Тік
cmd-walls-normal = Бет нормалі бойымен
part-pick-face-up-to = Созу жететін бетті шертіңіз
# Thread: switches that replace the standard values with own ones.
# Measure: two items that give no distance and no angle.
m3-no-value = Бұл жұп үшін сан жоқ: мысалы, қисық қырдың жалғыз арақашықтығы болмайды. Төбелерді, түзу қырларды не жазық беттерді таңдаңыз
# Өлшеу: таңдалған екі элемент, біріншісі мен екіншісі.
m3-pair = { $first } - { $second }
# Өлшеу: бірінші нүктеден екіншісіне дейінгі X, Y және Z бойынша жол.
m3-delta = Δ { $dx } / { $dy } / { $dz }
# Sketch on a face of another part while "In context" is off.
part-sketch-needs-in-context = Бұл бет басқа бөлшекке тиесілі. Онда эскиз салу үшін навигация жолағында «Контекстте» ауыстырғышын қосыңыз
part-axis-needs-in-context = Бұл қыр басқа бөлшекке тиесілі. Оны ось ретінде алу үшін навигация жолағында «Контекстте» ауыстырғышын қосыңыз
part-face-needs-in-context = Бұл бет басқа бөлшекке тиесілі. Оны алу үшін навигация жолағында «Контекстте» ауыстырғышын қосыңыз
part-body-needs-in-context = Бұл дене басқа бөлшекке тиесілі. Оны алу үшін навигация жолағында «Контекстте» қосыңыз
# The title of a properties card the Part does not know.
part-card-unknown = Белгісіз қасиеттер карточкасы
# Faults of the program in what the Part workbench declares, shown when the workbench list is built.
workbench-bad-article = «{ $path }» анықтама мақаласының жолы жарамсыз. Бұл бағдарламаның ақауы.
workbench-bad-binding = «{ $text }» әдепкі пернесі перне емес. Бұл бағдарламаның ақауы.
workbench-bad-action = «{ $code }» командасы ешбір әрекетті атамайды. Бұл бағдарламаның ақауы.
workbench-no-row = Тақырыбын командасы беретін «{ $tool }» құралын ешбір команда алмайды. Бұл бағдарламаның ақауы.
workbench-bad-section = «{ $name }» анықтама бөлімі жарамсыз. Бұл бағдарламаның ақауы.
workbench-bad-setting = «{ $name }» баптауының жарамды ауқымы жоқ. Бұл бағдарламаның ақауы.
part-bad-groove = Бөлшек: { $standard } стандартының бұранда ойығы тұйық профиль емес. Бұл бағдарламаның ақауы.

## qymcad-assembly

# Faults of the program in what the Assembly workbench declares, shown when the workbench list is built.
# Drag and move of a component: why nothing moves.
asm-drag-drives-joint = Бұл бөлшекті орналастыратын қосылыс сүйреуге ілеспейді: оның қозғалысы формуламен берілген немесе курсор әлі қозғалмаған. Әрі қарай сүйреңіз немесе қосылыстың мәндерін өзгертіңіз
asm-drag-held = Бұл бөлшек қозғалмайды: ол бекітілген немесе өзгертіліп жатқан жинақтан тыс жатыр. Бекітуді босатыңыз немесе оның жинағына кіріңіз
asm-gizmo-joint-holds = Бұл компонентті орналастыратын қосылыс оған еркін қозғалыс қалдырмайды. Оны жылжыту үшін қосылыстың мәндерін өзгертіңіз
# A plane pick that is not a known plane (mirror and other tools that take a plane).
asm-plane-not-flat = Бұл бет жазық емес немесе жазықтық әлі құрылмаған. Жазық бетті не датум-жазықтықты таңдаңыз
# Interference check while it runs.
asm-interference-measuring = Қиылысу тексерілуде…
# Insert component: the tool that names the part a copy copies.
insert-pick-copy = Көшірме болып табылатын бөлшекті шертіңіз
insert-pick-source = Ол көшіруге тиіс бөлшекті шертіңіз
insert-not-a-copy = Бұл бөлшек басқа бөлшектің көшірмесі емес. Көшірме ретінде енгізілген бөлшекті шертіңіз
# Component pattern: switches and axis choices.
comp-create-clones = Клондар жасау
comp-create-clones-hint = Қосулы: әр көшірме бастапқы бөлшектің әр өзгерісін қайталайды. Өшірулі: әр көшірме - жеке бөлшек, оны бөлек өзгертеді.
comp-second-direction = Екінші бағыт
comp-third-direction = Үшінші бағыт
dir-x = X
dir-y = Y
dir-z = Z
# Joint: the first anchor.
jt-pick-anchor-a = Бірінші бөлшектен тіректі таңдаңыз
# Joint: the degrees of freedom, the switch that fixes each and the value it is fixed at.
j-lock-first = 1-еркіндік дәрежесін бекіту
j-lock-second = 2-еркіндік дәрежесін бекіту
j-lock-third = 3-еркіндік дәрежесін бекіту
j-reads-length = { $value }
j-reads-angle = { $value }°
j-fault-said = { $said } { $hint }
j-limit-of = { $what }: мин.
j-drive-first = 1-еркіндік дәрежесі
j-drive-second = 2-еркіндік дәрежесі
j-drive-third = 3-еркіндік дәрежесі
# Joint animation with nothing to play.
j-anim-no-range = Бұл қозғалыстың ойнататын ауқымы жоқ: қосылыс мұнда қозғалмайды, бөлшек құрылмаған немесе шектер орын қалдырмайды. Қосылыстың түрі мен шектерін тексеріңіз
# Joint being edited: the words of each end, tagged A or B, as both ends show at once.
j-axis-pick-a = A тірегінің осі бойымен жүретін қырды не бетті таңдаңыз
j-axis-pick-b = B тірегінің осі бойымен жүретін қырды не бетті таңдаңыз
j-axis-auto-a = Автоматты ось (A)
j-axis-auto-b = Автоматты ось (B)
j-roll-90 = 90°
j-point-a = Нүкте (A)
j-point-b = Нүкте (B)
j-turn-a = Бұрылыс (A)
j-turn-b = Бұрылыс (B)
j-offset-x-a = X ығысуы (A)
j-offset-y-a = Y ығысуы (A)
j-offset-z-a = Z ығысуы (A)
j-offset-x-b = X ығысуы (B)
j-offset-y-b = Y ығысуы (B)
j-offset-z-b = Z ығысуы (B)
# Joints panel: rows of the lists and group titles.
jp-stop-of-slot = { $stop } — { $slot }
jp-part-row = { $name }
jp-conn-row = { $name } — { $part }
jp-mate-row = { $name }
jp-mate-kind-parts = { $kind }: { $parts }
jp-mate-kind-parts-ratio = { $kind }: { $parts }; { $what }: { $value }
jp-parts-joined = { $a } <-> { $b }
jp-rule-said = { $name }: { $said }
