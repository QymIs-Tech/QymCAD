### The words of the model: names of records and operations, the step names of undo, refusals of the document,
### the rebuild, files, the session and the scene.
### Keys on the left are IDs - do not translate them. Values on the right are what the user sees.

## qymcad-doc - the names of records and of kinds of operation

# The words of a kind of record that has no name of its own.
record-external-ref = Басқа бөлшекке сілтеме
record-sketch-point = Эскиз нүктесі
record-sketch-curve = Эскиз қисығы
record-constraint = Байланыс
record-figure = Фигура
record-sketch-pattern = Эскиз массиві
record-sketch-mirror = Эскиз айнасы
record-text = Мәтін
record-note = Ескертпе
record-projection = Проекция
record-offset = Эквидистанта
record-contour = Контур

# A name the program made: the kind of the record as it stands, and its number ("Revolute 2").
name-auto-kind = { $kind } { $ordinal }
name-auto-sketch = Эскиз { $ordinal }
name-auto-part = Бөлшек { $ordinal }
name-auto-assembly = Жинақ { $ordinal }
name-auto-body = Дене { $ordinal }
name-auto-node = Операция { $ordinal }
name-auto-plane = Жазықтық { $ordinal }
name-auto-point = Нүкте { $ordinal }
name-auto-axis = Ось { $ordinal }
name-auto-joint = Қосылыс { $ordinal }
name-auto-connector = Коннектор { $ordinal }
name-auto-mate = Байланыс { $ordinal }
name-auto-relation = Қатынас { $ordinal }
name-auto-comp-pattern = Компоненттер массиві { $ordinal }
name-auto-param = Параметр { $ordinal }

# The name of a kind of operation of the timeline.
feature-sketch = Эскиз
feature-plane = Жазықтық
feature-point = Нүкте
feature-axis = Ось
feature-prism = Созу
feature-revolve = Айналдыру
feature-sweep = Траектория бойымен созу
feature-loft = Лофт
feature-primitive = Примитив
feature-fillet = Дөңгелектеу
feature-chamfer = Фаска
feature-shell = Қабық
feature-draft = Еңіс
feature-hole = Тесік
feature-thread = Бұранда
feature-auger = Шнек
feature-push-face = Бетті жылжыту
feature-remove-face = Бетті жою
feature-thicken = Қалыңдату
feature-face-copy = Бет көшірмесі
feature-offset-surface = Бет-қабатты ығыстыру
feature-surface-replace = Бетті ауыстыру
feature-patch = Жамау
feature-stitch = Тігу
feature-trim = Бет-қабатты қию
feature-split-face = Беттерді бөлу
feature-split-body = Денені бөлу
feature-mirror = Айна
feature-linear-array = Сызықтық массив
feature-circular-array = Дөңгелек массив
feature-body-boolean = Денелердің буль операциясы
feature-move = Жылжыту
feature-piece = Бөлшектің бөлігі
feature-mirror-part = Айналық бөлшек
feature-instance = Бөлшек көшірмесі
feature-comp-pattern = Компоненттер массиві
feature-import = Импорт
feature-mesh-piece = Файлдан алынған тор
feature-mesh-solid = Тордан дене
feature-mesh-recognised = Танылған тор

# Refusals of the document.
value-not-clearable = Бұл мәнді бос қалдыруға болмайды: элементке ол керек. Оның орнына мән теріңіз.
world-no-place = Бұл элементтің кеңістікте орны жоқ, сондықтан оны көріністе көрсетуге де, өлшеуге де болмайды.

## qymcad-ops - the step names of undo, one per request

# Sketch
op-sketch-replace-seat = «{ $name }» эскизін басқа жазықтыққа көшіру
op-sketch-plane-where-it-stands = Эскиз тұрған жерде жазықтық салу
op-sketch-set-origin = «{ $name }» эскизін өз жазықтығында жылжыту
op-sketch-note = Ескертпе қою
op-sketch-make-driving = Өлшемді басқарушы ету
op-sketch-make-driven = Өлшемді анықтамалық ету
op-sketch-cut-at-crossing = Екі қисықты қиылысқан жерінен кесу
op-sketch-power-trim = Жол бойымен қию
op-sketch-corner-size = Бұрыш өлшемін өзгерту
op-sketch-scale = Қисықтарды масштабтау
op-sketch-pattern-delete = Қисықтар массивін жою
op-sketch-projection-release = Проекцияны босату
op-sketch-projection-remove = Проекцияны алып тастау
op-sketch-projections-lay = Проекцияланған қырларды салу
op-sketch-figure-size = Фигура өлшемін өзгерту
op-sketch-accept-found = «{ $name }» эскизі үшін табылған жазықтықты қабылдау
op-sketch-reference-point = Тірек нүктесін қою
op-sketch-switch-dimension = Өлшемді ауыстыру
op-sketch-move-note = Ескертпені жылжыту
op-sketch-node-tangent = Сплайн түйініндегі жанаманы өзгерту
op-sketch-stitch = Жақын нүктелерді тігу
op-sketch-move-to-component = «{ $name }» эскизін басқа компонентке көшіру

# Assembly
op-new-part = Жаңа бөлшек
op-new-assembly = Жаңа жинақ
op-clone-component = «{ $name }» көшірмесін жасау
op-show-component = «{ $name }» компонентін көрсету
op-hide-component = «{ $name }» компонентін жасыру
op-show-in-context = «{ $name }» контекстте көрсету
op-hide-in-context = «{ $name }» контекстте жасыру
op-refused-not-around = Контексттегі бөлшектің айналасында тек сол құрастырудың бөлшегін көрсетуге не жасыруға болады
op-add-to-context = «{ $name }» контекстке қосу
op-remove-from-context = «{ $name }» контекстен алып тастау
op-refused-not-in-context = Бұл компонент контекстке қосылмаған
op-refused-in-context-already = Бұл компонент контексте бар немесе бөлшекті қамтиды
op-show-all-components = Барлық компоненттерді көрсету
op-hide-all-components = Барлық компоненттерді жасыру
op-change-joint = «{ $name }» қосылысын өзгерту
op-change-connector = «{ $name }» коннекторын өзгерту
op-delete-connector = «{ $name }» коннекторын жою
op-change-mate = «{ $name }» байланысын өзгерту
op-change-relation = «{ $name }» қатынасын өзгерту
op-change-comp-pattern = «{ $name }» массивін өзгерту
op-delete-comp-pattern = «{ $name }» массивін жою
op-add-external-ref = «{ $name }» ішінен басқа бөлшекке сілтеме жасау
op-remove-external-ref = «{ $name }» сілтемесін алып тастау

# Operations of the timeline
op-change-node = «{ $name }» операциясын өзгерту
op-move-body = Денені жылжыту
op-delete-body = «{ $name }» денесін жою
op-accept-found-by-place = «{ $name }» үшін табылған сілтемелерді қабылдау
op-set-body-look = Дененің көрінісін өзгерту
op-reorder-node = «{ $name }» операциясының орнын ауыстыру
op-set-fill = «{ $name }» аймақтарын өзгерту

# Values and parameters
op-add-param = Жаңа «{ $name }» параметрі
op-rename-name = «{ $from }» атауын «{ $to }» деп өзгерту
op-set-named-value = «{ $name }» мәнін өзгерту
op-set-value = Мәнді өзгерту
op-name-value = Мәнге «{ $name }» атауын беру
op-unname-value = «{ $name }» атауын алып тастау
op-clear-named-value = «{ $name }» мәнін тазарту
op-clear-value = Мәнді тазарту

# The document
op-set-meta = Жоба қасиеттерін өзгерту
op-set-units = Бірліктер: { $units }
op-date-created = Құжатқа күн қою
op-free-contour-offset = Контурды ығыстыру
op-free-contour-mirror = Контурды айналы бейнелеу
op-free-contour-row = Контурды қатарға қою
op-free-contour-combine = Екі контурды біріктіру
op-free-contour-move = Контурды жылжыту
op-free-contour-turn = Контурды бұру
op-free-contour-scale = Контурды масштабтау
op-free-contour-delete = Контурларды жою
units-millimetre = Миллиметр
units-inch = Дюйм

# Files, clipboard and batches of steps
op-land-import = «{ $file }» файлын импорттау
op-land-drawing = «{ $file }» сызбасын импорттау
op-rescale-import = «{ $file }» масштабын өзгерту
op-remove-source = «{ $file }» файлын алып тастау
op-graft-part = Кітапхана бұйымын кірістіру
op-paste-components = { $count ->
    [one] Бір компонентті кірістіру
   *[other] { $count } компонентті кірістіру
}
op-move-components = { $count ->
    [one] Бір компонентті осында жылжыту
   *[other] { $count } компонентті осында жылжыту
}
op-paste-sketch = Эскизді кірістіру
op-paste-feature = Операцияны кірістіру
op-paste-geometry = { $count ->
    [one] Бір қисықты кірістіру
   *[other] { $count } қисықты кірістіру
}
op-move-geometry = { $count ->
    [one] Бір қисықты осында жылжыту
   *[other] { $count } қисықты осында жылжыту
}
op-batch = Бірнеше қадам
op-batch-steps = { $steps }

## qymcad-ops - captions of the numbers of an operation

f-step-x = X қадамы
f-step-y = Y қадамы
f-step-z = Z қадамы
f-step-along = Қыр бойымен қадам
f-step2-x = 2-қадам X
f-step2-y = 2-қадам Y
f-step2-z = 2-қадам Z
f-step2-along = Қыр бойымен 2-қадам
f-step3-x = 3-қадам X
f-step3-y = 3-қадам Y
f-step3-z = 3-қадам Z
f-step3-along = Қыр бойымен 3-қадам
f-scale = Масштаб
f-move-x = X бойымен жылжыту
f-move-y = Y бойымен жылжыту
f-move-z = Z бойымен жылжыту
f-turn-x = X осін айнала бұру
f-turn-y = Y осін айнала бұру
f-turn-z = Z осін айнала бұру
th-starts = Кірмелер саны
part-at-x = X орны
part-at-y = Y орны
part-at-z = Z орны
part-dir-x = X бағыты
part-dir-y = Y бағыты
part-dir-z = Z бағыты

## qymcad-ops - refusals of the sketch

sketch-shape-no-size = Пішіннің өлшемі жоқ: оның нүктелері бір жерге түседі немесе бір сызықта жатыр. Нүктелерді бір-бірінен алшақ сүйреп, қайталап көріңіз.
sketch-pattern-too-large = { $count } данадан тұратын массив бағдарлама сала алатыннан көп. Санын азайтыңыз.
sketch-pattern-no-direction = Таңдалған нысан массив қатарына бағыт бермейді. Массив салмаған эскиз түзуін таңдаңыз.
sketch-pattern-no-path = Таңдалған қисықтар бір жол құрмайды. Ұшы ұшына жалғасқан, ешқайсысын массив салмаған қисықтарды таңдаңыз.
sketch-mirror-no-axis = Таңдалған элемент айналау үшін сызық бермейді. Түзу сызықты не осьті таңдаңыз.
sketch-corner-not-two-curves = Мұнда бұрыш жоқ: екі қисық бір нүктеде аяқталуы керек. Ұштары түйісетін екі қисықты таңдаңыз.
sketch-corner-straight-joint = Қисықтар бір түзу бойымен түйіседі: дөңгелектейтін не фаска салатын бұрыш жоқ.
sketch-corner-straight-passed = { $count ->
    [one] Бір түйіс түзу, сондықтан өткізіліп жіберілді: онда бұрыш жоқ.
   *[other] { $count } түйіс түзу, сондықтан өткізіліп жіберілді: оларда бұрыш жоқ.
}
sketch-corner-does-not-fit = Дөңгелектеу не фаска бұрышқа сыймайды, сондықтан ешбір бұрыш өзгертілмеді. Мәнді кішірейтіңіз.
sketch-not-a-corner = Бұл қисық бұрыштың дөңгелектеуі не фаскасы емес, сондықтан оның бұрыш өлшемі жоқ.
sketch-figure-size-kind = Бұл өлшем фигураның басқа түріне тиесілі.
sketch-no-crossing = Қисықтар қиылыспайды.
sketch-extend-meets-nothing = Ұзартылған қисық ештеңеге жетпейді. Ол жететін қисық салыңыз немесе басқа ұшын таңдаңыз.
sketch-extend-end-joined = Бұл ұш басқа қисыққа жалғанған: оны ұзарту түйісті үзеді. Бос ұшты таңдаңыз.
sketch-break-at-end = Қисықтың ұшындағы үзу ештеңені кеспейді. Қисықтың ішіндегі нүктені таңдаңыз.
sketch-frame-point = Эскиздің координаталар басы мен осьтерін жылжытуға не жоюға болмайды.
sketch-nothing-chosen = Ештеңе таңдалмаған. Жұмыс істейтін қисықтарды не нүктелерді таңдаңыз.
sketch-constraint-redundant = Эскизде бұл бар: байланыс ештеңе қоспайды.
sk-place-held = Эскиз байланыстары оны басқа жерде ұстайды. Ұстап тұрған байланысты алыңыз немесе басқа орын теріңіз.
sketch-constraint-conflicts = Байланыс эскиздегі бар байланыстар мен өлшемдерге қайшы. Олардың бірін алып тастаңыз, мәнді өзгертіңіз немесе өлшемді анықтамалық етіңіз.
sketch-constraint-measures = Бұл байланыс емес, өлшем. Оны өлшем құралымен қосыңыз.
sketch-dimension-measures-nothing = Бұл байланыс ештеңені өлшемейді, сондықтан өлшем бола алмайды.
sketch-not-a-dimension = Бұл байланыс өлшем емес.
sketch-reference-no-place = Қисықта мұндай орын жоқ. Кесіндінің не доғаның ортасын немесе қисық жететін ширекті көрсетіңіз.
sketch-reference-held = Онда нүкте бар. Сол нүктені пайдаланыңыз.
sketch-dimension-no-switch = Бұл өлшемді бұлай ауыстыруға болмайды.
sketch-not-a-spline-node = Бұл нүкте сплайн түйіні емес.
sketch-move-same-component = Эскиз осы компонентте тұр.
sketch-move-on-face = Дененің бетіндегі эскиз сол дененің компонентінде қалады.
free-contour-gone = Контур енді құжатта жоқ.
free-contour-broken = Контур қисықтары тұйықталмайды. Контурды жойып, қайта сызыңыз.
free-contour-not-closed = Контур тұйық емес. Тұйық контурды таңдаңыз.
free-contour-combine-itself = Екі түрлі контурды таңдаңыз.
sketch-constraint-same-point = Байланыс нүктені өзіне байлай алмайды. Екі түрлі нүктені таңдаңыз.
sketch-text-empty = Мәтін бос. Кемінде бір әріп теріңіз.
sketch-note-empty = Ескертпе бос. Кемінде бір әріп теріңіз.
sketch-too-few-points = Кемінде екі нүкте керек.
sketch-seat-face-of-own-part = Бұл бет басқа бөлшекке емес, эскиздің өз бөлшегіне тиесілі.
sketch-seat-face-of-other-part = Бұл бет басқа бөлшекке тиесілі. Эскиз оған сілтемені сақтауы үшін оны басқа бөлшектің беті ретінде таңдаңыз.
sketch-seat-plane-of-other-part = Бұл тірек жазықтығы басқа бөлшекке тиесілі. Эскиздің өз бөлшегінің жазықтығын немесе басқа бөлшектің бетін таңдаңыз.
sketch-seat-built-on-it = Эскиз өзінен құрылған нәрсені оқи алмайды. Басқа бетті, жазықтықты немесе денені таңдаңыз.
sketch-projections-nothing-to-lay = Салатын ештеңе жоқ: әр проекцияланған қырдың қисығы бар немесе олар үшін әлі ештеңе құрылмаған.
sketch-scale-of-nothing = 1 көбейткіші ештеңені өзгертпейді. Бірден үлкен не кіші сан теріңіз.
sketch-rebind-unknown = Эскизде мұнда аталған элемент жоқ. Оны қайта таңдаңыз.
sketch-circle-touches-two = Қисықтарды жанайтын шеңберге дәл екі қисық керек. Екеуін таңдаңыз.
sketch-arc-not-at-end = Доға қисықтың ұшынан басталуы керек. Сызықтың не доғаның ұшын таңдаңыз.
sketch-value-not-reached = Эскиз бұл мәнге жете алмайды: геометрия оған дейін көнбей қалады. Ағымдағыға жақынырақ мәнді көріңіз немесе геометрияны ұстап тұрған байланысты алып тастаңыз.
sketch-does-not-solve = Эскизді сұралғандай шешу мүмкін емес. Соңғы өзгерісті болдырмаңыз немесе геометрияны ұстап тұрған байланысты не өлшемді алып тастаңыз.
name-empty = Атау бос. Атау теріңіз.
name-taken-here = { $name } атауы мұнда бос емес. Басқа атау теріңіз.

## qymcad-ops - refusals of operations of the part

array-step-zero = Қадам нөлге тең, сондықтан барлық көшірме бір жерде тұрар еді. Қадамды беріңіз.
array-of-one = Бір данадан тұратын массив — жай дененің өзі. Санын екі не одан көп етіп беріңіз.
pattern-too-large = { $asked } данадан тұратын массив { $limit } шегінен асады. Санын азайтыңыз.
feature-same-body-twice = Бір дене екі рет таңдалған. Басқа денені таңдаңыз.
feature-source-not-part = Бастапқы нысан бөлшек болуы керек.
feature-source-own-part = Бөлшек денесін өзінен ала алмайды. Басқа бөлшекті таңдаңыз.
piece-of-own-part = Бұл дене осы бөлшектің денесі болып тұр. Басқа бөлшектің денесін таңдаңыз.
feature-needs-part = Бұл операция бөлшекте жұмыс істейді. Бөлшекті ашыңыз немесе жасаңыз.
feature-body-of-other-part = Операция басқа бөлшектің денесін оқиды. Бөлшек тек өз денелерінің негізінде құрылады: осы бөлшектің денесін таңдаңыз.
feature-record-held = Бұл элементті басқа операция ұстап тұр.
feature-change-other-kind = Өзгеріс бұл операциядан басқа түрдегі операцияға арналған.
feature-no-profile = Ешбір аймақ таңдалмаған. Эскиздің тұйық контурын шертіңіз.
fill-not-profiled = Бұл операция аймақтарды қабылдамайды.
fill-empty = Ешбір аймақ таңдалмаған. Кемінде бір аймақты таңдаңыз.
split-body-needs-two-pieces = Бөлу денені бүтін қалдырады. Жазықтықты не бетті денені қиятындай орналастырыңыз.
stitch-needs-two-sheets = Тігуге кемінде екі бет-қабат керек. Тағы бір бет-қабатты таңдаңыз.
revolve-axis-square-to-plane = Ось эскиз жазықтығына перпендикуляр, сондықтан профиль өз жазықтығында айналар еді. Эскиз жазықтығында жатқан осьті таңдаңыз.
sweep-path-in-profile-sketch = Траектория профиль эскизінде жатыр. Траекторияны профильді кесіп өтетін басқа эскизде салыңыз.
loft-needs-two-sections = Лофтқа кемінде екі қима керек.
loft-sections-share-sketch = Екі қима бір эскизде жатыр. Лофттың әр қимасы өз эскизінен алынуы керек.
torus-tube-not-under-ring = Түтік радиусы сақина радиусынан кіші болуы керек.
delete-piece-alone = Бұл дене операцияның өз денесі. Оның орнына операцияны жойыңыз.
delete-piece-last = Бұл қалған соңғы бөлік. Оның орнына операцияны жойыңыз.
accept-name-not-held = Операцияда мұнда аталған сілтеме жоқ. Оны қайта таңдаңыз.
datum-axis-direction-zero = Бағыт нөлге тең. X, Y және Z мәндерінің кемінде біреуін беріңіз.
datum-axis-points-same = Оське екі түрлі нүкте керек.
datum-assembly-on-body = Жинақта көмекші элемент оның бөлшегінің бетінде, қырында не төбесінде, негізгі жазықтықтан, басқа көмекші элементтен немесе мәндер бойынша салынады. Солардың бірін таңдаңыз.
datum-assembly-part-elsewhere = Бет, қыр не төбе осы жинақтан тыс бөлшекке тиесілі. Оған орнатылған бөлшектің элементін таңдаңыз.
datum-placed-from-itself = Датумды өзінен орналастыруға болмайды. Басқа тіректі таңдаңыз.
datum-base-built-on-it = Көмекші геометрия өзінен құрылған нәрседе тұра алмайды. Басқа бетті, қырды немесе көмекші элементті таңдаңыз.
rebuild-face-off-profile = Бет профильдің басқа аймақтарының жазықтығында жатпайды. Сол жазықтықтағы бетті көрсетіңіз.
rebuild-sketch-off-profile = { $sketch } аймақтары профильдің басқа аймақтарының жазықтығында жатпайды. Сол жазықтықтағы аймақтарды таңдаңыз.
profile-region-off-plane = Аймақ профильдің басқа аймақтарының жазықтығында жатпайды. Сол жазықтықтағы аймақты таңдаңыз.
rebuild-edge-turned-twice = Фасканың бір қыры екі рет аударылған. Оны бір рет аударыңыз.
rebuild-edge-set-off-edges = Өз өлшемі бар қыр операция қырларына кірмейді. Оны операцияға таңдаңыз немесе өлшемін алып тастаңыз.
rebuild-face-no-outline = Беттің контуры аймаққа тұйықталмайды. Басқа бетті көрсетіңіз.
rebuild-face-not-flat = Бет жазық емес. Жазық бетті таңдаңыз.
hole-recess-not-wider = { $recess } ойығы { $hole } тесігінен кең емес. Ойықты тесіктен кеңірек етіп беріңіз.
thread-pitch-too-small = { $pitch } қадамы тым кіші.
thread-too-many-turns = { $turns } орам тым көп: ең көбі { $limit }. Қадамды үлкейтіңіз немесе бұранданы қысқартыңыз.
auger-flight-not-under-pitch = Қалыңдығы { $thickness } қалақ { $pitch } қадамына сыймайды. Қалақты қадамнан жұқа етіңіз.
helix-run-outs-past-length = Жүгірістер бірге ({ $ends }) бұрандадан ({ $length }) ұзын. Жүгірістерді қысқартыңыз немесе бұранданы ұзартыңыз.

## qymcad-ops - refusals of the assembly

connector-anchor-outside-owner = Коннектор өз компонентінен тыс геометрияға қойылған. Компоненттің өз геометриясын таңдаңыз.
connector-axis-no-direction = Нүкте бағыт бермейді. Коннектор осі үшін қырды, осьті не бетті таңдаңыз.
joint-connector-taken = Бұл коннектор басқа қосылысқа тиесілі. Басқа орынды таңдаңыз.
joint-outside-active-assembly = Бұл компонент өзгертіліп жатқан жинақтан тыс. Екі компонентті де ұстайтын жинақты ашыңыз немесе осы жинақтың ішіндегі компонентті таңдаңыз.
joint-one-connector = Қосылыстың екі жағы да бір коннектор. Екіншісін таңдаңыз.
joint-same-part = Екі жағы да бір компонентте. Екінші компонентті таңдаңыз.
joint-owner-inside-other = Бір компонент екіншісінің ішінде тұр. Қатар тұрған компоненттерді қосыңыз.
joint-same-subassembly = Екі компонент те бір ішкі жинақтың ішінде. Сол ішкі жинақты ашып, оларды сонда қосыңыз.
joint-as-built-not-finite = Ағымдағы орналасуда ақырлы емес сан бар. Компоненттерді жылжытып, қайталап көріңіз.
mate-change-other-kind = Байланыс өз түрін өзгерте алмайды. Оны жойып, жаңасын жасаңыз.
width-mate-not-distinct = Екі қабырға мен шығыңқы бөлік үш түрлі орын болуы керек.
tangent-mate-needs-faces = Жанасу байланысына беттер керек. Әр компоненттің бір бетін таңдаңыз.
relation-same-slot = Қатынастың екі жағы да бір қозғалыс. Екіншісін таңдаңыз.
relation-needs-one-joint = Бұл қатынас бір қосылыстың екі қозғалысын байланыстырады. Екеуін де бір қосылыстан таңдаңыз.
relation-needs-two-joints = Бұл қатынас екі қосылыстың қозғалыстарын байланыстырады. Екіншісін басқа қосылыстан таңдаңыз.
relation-slot-not-free = Қатаң қосылыста байланыстыратын қозғалыс жоқ. Қозғалатын қосылысты таңдаңыз.
relation-needs-turn = Бұл қозғалыс бұрылыс емес. Бұрылатын қосылысты таңдаңыз.
relation-needs-travel = Бұл қозғалыс жүріс емес. Сырғанайтын қосылысты таңдаңыз.
comp-pattern-source-fixed = Массивтің бастапқы нысанын өзгертуге болмайды. Массивті жойып, жаңасын жасаңыз.
comp-pattern-too-many = { $count } данадан тұратын массив { $limit } шегінен асады. Санын азайтыңыз.
external-ref-own-part = Бет бөлшектің өзіне тиесілі: сілтеме жасайтын ештеңе жоқ.
external-ref-own-sketch = Эскиз бөлшектің өзіне тиесілі: сілтеме жасайтын ештеңе жоқ.
external-ref-exists = Бұл сілтеме бар.
external-ref-face-not-known = Сілтеме жасалған беттің орны белгісіз: ол тұрған бөлшек құрылмаған. Бөлшекті қайта құрып, қайталап көріңіз.
external-ref-sketch-not-known = Сілтеме жасалған эскиздің орны белгісіз: ол тұрған компонент құрылмаған. Оны қайта құрып, қайталап көріңіз.
external-ref-edge-not-known = Сілтеме жасалған қырдың орны белгісіз: ол тұрған бөлшек құрылмаған. Бөлшекті қайта құрып, қайталап көріңіз.
component-placement-not-finite = Орналасуда ақырлы емес сан бар. Орнын қайта теріңіз.
component-clone-part-only = Тек бөлшек клондалады. Жинақты емес, бөлшекті таңдаңыз.
component-already-there = Компонент осы жинақта бар.
component-after-itself = Компонентті өзінен кейін қоюға болмайды.
component-not-sibling = Екі компонент әртүрлі жинақта тұр. Сол жинақтың компонентін таңдаңыз.
group-too-few = Топтау үшін кемінде екі компонентті таңдаңыз.
group-parents-differ = Компоненттер әртүрлі жинақта тұр. Бір жинақтың компоненттерін таңдаңыз.
pull-nothing-moved = Ештеңе жылжымады.
pull-component-twice = Бір сүйреуде бір компонент екі рет жылжытылады.
mirror-source-no-body = Айналдыратын ештеңе жоқ: онда денесі бар бөлшек жоқ. Ондай бөлшегі бар бөлшекті не ішкі жинақты көрсетіңіз.
mirror-into-its-source = Құрамдасты өзінің ішіне айналдыруға болмайды. Одан тыс жинақты көрсетіңіз.
mirror-image-placed-by-plane = Бұл ішкі жинақтың айнасы: ол жазықтық қойған жерде тұрады. Айна жазықтығын өзгертіңіз.
mirror-apart-one-body = Бірнеше денелі бөлшек жеке бөлшек ретінде тек клондармен айналанады. «Клондар жасау» белгілеңіз не бір денелі бөлшекті айналаңыз.
mirror-plane-not-finite = Айна жазықтығында ақырлы емес сан бар. Жазықтықты қайта таңдаңыз.
mirror-pattern-not-laid = Ішкі жинақ ішіндегі компоненттер массивін айнада салу мүмкін емес: оның осі еш жерде тұрмайды не бұрышы кері бұруға тым терең формула. Массивтің осін не бұрышын түзетіп, қайта айналаңыз.
clone-pattern-not-laid = Ішкі жинақ ішіндегі компоненттер массивін оның көшірмесіне салу мүмкін емес: оның осі еш жерде тұрмайды. Массивтің осін түзетіп, көшірмелер санын қайта өзгертіңіз.

## qymcad-ops - refusals of files, the clipboard and batches

land-drawing-no-sketch = Сызбаны орналастыру мүмкін болмады: ол үшін эскиз жасалмады.
land-drawing-empty = Сызбада бірде-бір қисық жоқ.
land-drawing-curve-not-finite = Сызбаның бір қисығында ақырлы емес сан бар. Файл бүлінген.
land-rescale-reads-nothing = Модельде бұл файлды ештеңе оқымайды, сондықтан масштабтайтын ештеңе жоқ.
land-import-empty = Файл ештеңе әкелмейді.
land-import-tree-broken = Файлдың құрылымы үйлеспейді: бөлшек өзінде жоқ тектік элементті не қайталанатын бөлшекті атайды.
land-import-solid-missing = Аталған дене файлда жоқ.
paste-feature-not-on-face = Операцияны мұнда кірістіруге болмайды. Оны орналастыратын бетті таңдап, содан соң кірістіріңіз.
paste-components-none = Алмасу буферінде компонент жоқ.
paste-cut-into-itself = Қиып алынған компоненттерді өздерінің ішіне кірістіруге болмайды. Басқа жинақты таңдаңыз.
paste-geometry-empty = Кірістіретін ештеңе жоқ: ешбір қисық таңдалмаған.
clip-let-go-numberless = Көшірілген нәрсе сақталмады: бір өлшемнің мәні жоқ, оны басқа құжатқа кірістіру мүмкін емес.
clip-let-go-operation = Көшірілген операция сақталмады: операция тек өз құжатында кірістіріледі.
paste-geometry-not-finite = Кірістіру орнында ақырлы емес сан бар. Қайта кірістіріңіз.
paste-geometry-loose = Көшірілген қисық көшірілмеген нүктені атайды. Қисықтарды ұштарымен бірге көшіріңіз.
paste-sketch-not-made = Кірістіру үшін эскиз жасау мүмкін болмады.
clip-nothing-picked = Көшіру үшін ештеңе таңдалмаған.
batch-empty = Орындайтын қадам жоқ.
batch-made-step-not-before = Қадам кейінгі қадам жасайтын мәнді оқиды.
batch-made-record-missing = Қадам алдыңғы қадамдар жасамаған нүктені не қисықты атайды.
batch-made-body-missing = Қадам алдыңғы қадамдар жасамаған денені атайды.

## qymcad-rebuild - what a reference names, in a message about the reference

rebuild-what-anchor = Коннектор орны
rebuild-what-axis-edge = Ось қыры
rebuild-what-axis-face = Ось беті
rebuild-what-axis-vertex = Ось төбесі
rebuild-vertex = Төбе
rebuild-what-plane-face = Жазықтық беті
rebuild-what-point-vertex = Нүкте төбесі
rebuild-what-projected-edges = Проекцияланған қырлар
rebuild-what-projected-face = Проекцияланған бет
rebuild-what-reference = Сілтеме
rebuild-what-sketch-face = Эскиз беті
rebuild-what-fillet-edges = Дөңгелектеу қырлары
rebuild-what-fillet-vertex = Дөңгелектеу төбесі
rebuild-what-fillet-face = Дөңгелектеудің тірек беті
rebuild-what-chamfer-edges = Фаска қырлары
rebuild-what-chamfer-face = Фасканың тірек беті
rebuild-what-shell-faces = Қабық беттері
rebuild-what-draft-faces = Еңіс беттері
rebuild-what-draft-neutral = Бейтарап жазықтық
rebuild-what-hole-face = Тесік беті
rebuild-what-rim = Жиек қыры
rebuild-what-push-face = Жылжытылатын бет
rebuild-what-removed-faces = Жойылатын беттер
rebuild-what-thicken-face = Қалыңдатылатын бет
rebuild-what-up-to-face = Созу жететін бет
rebuild-what-path-edges = Траектория қырлары
rebuild-what-cut-face = Кесетін жазықтық беті
rebuild-what-copied-faces = Көшірілетін беттер
rebuild-what-offset-faces = Ығыстырылатын беттер
rebuild-what-replaced-faces = Ауыстырылатын беттер
rebuild-what-patch-edges = Жамау қырлары

## qymcad-rebuild - the rebuild and its refusals

rebuild-found-by-place = Бұл операцияның сілтемесі атауы бойынша табылмады, орны бойынша алынды. Дұрыс бет немесе қыр алынғанын тексеріп, оны қасиеттерде қабылдаңыз немесе қайта таңдаңыз.
rebuild-contours-lost = Бұл операцияның { $asked } контурының { $lost }-і эскизде қисықтарын жоғалтып, өткізіліп жіберілді; ол қалғандарынан құрылды. Оны ашып, аймақтарды қайта таңдаңыз.
rebuild-sketch-seat-lost = Бұл эскиздің беті немесе жазықтығы табылмады: эскиз бұрын тұрған жерінде тұр. Оны ашып, басқа бетке немесе жазықтыққа қойыңыз.
rebuild-rebuilt-otherwise = Осы операцияның { $body } денесі енді файлда сақталғаннан басқаша шығады: көлемі { $now } мм³, файлда — { $saved } мм³. Операцияны және ол тұрған негізді тексеріңіз.
rebuild-saved-body-gone = Файлда осы операцияның { $body } денесі сақталған ({ $saved } мм³), бірақ операция оны енді жасамайды. Операцияны және ол тұрған негізді тексеріңіз.
rebuild-body-not-saved = Операция енді файлда жоқ { $body } денені жасайды ({ $now } мм³). Операцияны және ол тұрған негізді тексеріңіз.
rebuild-cache-nothing-derived = Сақтайтын құрылған модель әлі жоқ.
rebuild-cache-unwritten = Құрылған модельді жобаның жанында сақтау мүмкін болмады. Келесі ашқанда ол қайта құрылады, бұл ұзағырақ уақыт алады.
rebuild-cache-unreadable = Жобаның жанында сақталған құрылған модельді оқу мүмкін болмады. Ол қайта құрылады.
rebuild-cache-version = Жобаның жанында сақталған құрылған модельді басқа нұсқа ({ $got }) жазған. Ол қайта құрылады.
rebuild-cache-other-document = Жобаның жанында сақталған құрылған модель басқа құжатқа тиесілі. Ол қайта құрылады.
rebuild-cache-body-broken = Жобаның жанында сақталған құрылған модельдің бір денесі бүлінген. Ол қайта құрылады.
rebuild-body-key-too-large = { $node } операциясын құру мүмкін емес: оның нөмірі тым үлкен. Жобаны сақтап, ақау туралы хабарлаңыз.
rebuild-input-gone = Бұл операция оқитын нәрсе ({ $id }) құжатта енді жоқ. Операцияны өзгертіп, оны қайта таңдаңыз.
rebuild-input-other-part = Операция басқа бөлшектің денесін оқиды ({ $node } операциясы). Бөлшек тек өз денелерінің негізінде құрылады: осы бөлшектің денесін таңдаңыз.
rebuild-no-part-body = Бұл операция жұмыс істейтін бөлшек денесі мұнда әлі жоқ. Дене жасайтын операциядан бастаңыз.
rebuild-input-not-built = Бұл операция оқитын дене құрылмаған ({ $node } операциясы). Алдымен сол операцияны түзетіңіз.
rebuild-not-repeatable = Массив { $node } операциясын қайталай алмайды: ол дене құрмайды. Дене құратын операцияларды көрсетіңіз: тесік, ойық, шығыңқы.
rebuild-part-has-no-body = Бұл көшірме қайталайтын бөлшекте дене жоқ ({ $part } бөлшегі). Алдымен сол бөлшекті түзетіңіз.
rebuild-datum-not-placed = Бұл операция оқитын датумды орналастыру мүмкін болмады ({ $datum }). Алдымен сол датумды түзетіңіз.
rebuild-part-not-placed = Қыр проекцияланған бөлшек ({ $part }) бұл құрастыруда еш жерде тұрмайды: { $why }
rebuild-edge-not-round = Қыр шеңбер емес. Дөңгелек қырды таңдаңыз.
rebuild-chord-at-vertices = Хорда бойынша дөңгелектеу төбелердегі радиустарды қабылдамайды. Радиус бойынша дөңгелектеңіз немесе төбелердегі радиустарды алып тастаңыз.
rebuild-legs-with-law = Екі катетті дөңгелектеу әр катетті әр қыр бойымен бір өлшеммен салады: ол төбелердегі, нүктелердегі не қырлардың радиустарын, хорданы, толық дөңгелектеуді және қыр кесіндісін алмайды. Тең катеттермен дөңгелектеңіз не оларды алып тастаңыз.
# A fillet refusal: radii of edges with a chord or radii at vertices.
rebuild-edge-radii-mixed = Қырларына өз радиустары берілген дөңгелету хорданы да, төбелер мен нүктелердегі радиустарды да қабылдамайды. «Әр қырдың радиусы» белгісін алыңыз немесе радиус бойынша дөңгелетіп, төбелер мен нүктелердегі радиустарды алып тастаңыз.
# A refusal of a fillet whose span of each edge ends where it starts or before it.
rebuild-span-backwards = Дөңгелектеудің әр қыр бөлігі басталған жерде не одан бұрын бітеді: соңын басынан әрі қойыңыз.
# A refusal of a partial fillet whose edge is given a span of its own twice.
rebuild-edge-span-twice = Дөңгелектеу қырына өз бөлігі екі рет берілген: біреуін қалдырыңыз.
# A fillet refusal: one edge given a radius of its own twice.
rebuild-edge-radius-twice = Дөңгелетудің бір қырына өз радиусы екі рет берілген. Оған бір радиус беріңіз.
# A refusal of a chamfer whose edge is in two sets of a size of their own.
rebuild-edge-size-twice = Фасканың бір қыры өз өлшемі бар екі жиынға кіреді. Оны бір жиында қалдырыңыз.
rebuild-point-off-edges = Дөңгелету нүктесі ол дөңгелетпейтін қырда тұр. Бұл қырды дөңгелетуге таңдаңыз немесе нүктені алып тастаңыз.
rebuild-points-at-one-share = Дөңгелетудің екі нүктесі қырдың бір орнында тұр. Біреуін жылжытыңыз немесе алып тастаңыз.
rebuild-face-not-round = Бет ось бермейді: ол цилиндр, конус, сфера не тор емес. Дөңгелек бетті таңдаңыз.
rebuild-axis-points-meet = Остің екі нүктесі бір орында тұр. Екі түрлі нүктені таңдаңыз.
rebuild-contour-not-region = Таңдалған контур ({ $contour }) қисықтардың қазіргі күйінде ешбір аймақты қоршамайды. Контурды тұйықтаңыз немесе басқасын таңдаңыз.
rebuild-contour-not-chain = Контур қисықтары ({ $contour }) ұшпа-ұш жалғаспайды. Олардың ұштарын біріктіріңіз.
rebuild-curve-unreadable = Эскиздің бір қисығында ({ $curve }) нүкте жетіспейді немесе өлшемі жоқ. Оны жойыңыз немесе қайта салыңыз.
rebuild-no-lone-points = Эскизде тесік орналастыратын жеке нүкте жоқ. Эскизде нүкте салыңыз.
rebuild-no-contour = Операция ешбір контурды қабылдамайды. Эскиздің тұйық контурын таңдаңыз.
rebuild-sketch-not-placed = Эскиз жазықтығын ({ $sketch }) орналастыру мүмкін болмады. Эскизді өзгертіп, оның жазықтығын қайта таңдаңыз.
rebuild-import-not-read = Импортталған файл ({ $source }) оқылмады. Модельді қайта құрыңыз.
rebuild-import-format = Импортталған файл ({ $source }) дәл денелерді сақтайтын форматта емес. Оны тор ретінде импорттаңыз.
rebuild-solid-not-in-file = Файлда { $solids ->
    [one] бір дене
   *[other] { $solids } дене
} бар, ал { $solid } денесі олардың арасында жоқ. Файлды қайта импорттаңыз.
rebuild-mesh-piece-unread = Импортталған файлдың торын ({ $source }) оқу мүмкін болмады. Файлды қайта импорттаңыз.
rebuild-mesh-body = Бұл дене - тор ({ $node }), ал операцияға дәл беттер керек. Алдымен торды «Тану» құралымен денеге айналдырыңыз.
rebuild-mesh-not-united = Тордың көшірмелері бір денеге біріктірілмейді. Көшірмелерді жаңа денелер етіп жасаңыз.
rebuild-pattern-too-large = { $asked } данадан тұратын массив бағдарлама құра алатыннан көп. Санын азайтыңыз.
rebuild-parcel-lost = Фонда орындалған қайта құрудың бір бөлігі жоғалды. Ол келесі қайта құруда қайта құрылады.
rebuild-anchor-not-placed = Коннекторды өз геометриясына орналастыру мүмкін болмады ({ $connector }). Коннекторды өзгертіп, оның орнын қайта таңдаңыз.
rebuild-mate-not-solvable = Бұл байланыс өзі атаған беттер арасында сақтала алмайды ({ $mate }). Басқа беттерді таңдаңыз.
rebuild-foreign-face-unheld = Эскиз ({ $sketch }) басқа бөлшектің бетінде тұр, ал сол бетке сілтеме алынып тасталды. Эскиз жазықтығын қайта таңдаңыз.
rebuild-foreign-edge-unheld = { $node } осі басқа бөлшектің қыры бойымен өтеді, ал сол қырға сілтеме алынып тасталды. Осьті қайта таңдаңыз.
rebuild-foreign-face-read-unheld = { $node } басқа бөлшектің бетін оқиды, ал сол бетке сілтеме алынып тасталды. Бетті қайта таңдаңыз.
rebuild-foreign-face-read-unplaced = { $node } басқа бөлшектің бетін оқиды, ал екі бөлшектің бірінің орны белгісіз.
rebuild-foreign-body-unheld = { $node } құрал ретінде басқа бөлшектің денесін алады, ал сол денеге сілтеме алынып тасталған. Денені қайта таңдаңыз.
rebuild-foreign-body-unplaced = { $node } құрал ретінде басқа бөлшектің денесін алады, ал екі бөлшектің бірінің орны белгісіз. Екі бөлшекті де орналастырып, қайта құрыңыз.
rebuild-foreign-sketch-unheld = { $node } басқа бөлшектің эскизі бойынша құрылады, ал сол эскизге сілтеме алынып тасталды. Эскизді қайта таңдаңыз.
rebuild-foreign-sketch-unplaced = { $node } басқа бөлшектің эскизі бойынша құрылады, ал екі бөлшектің бірінің орны белгісіз немесе басқа екі бөлшектің эскиздері алынған. Екі бөлшекті де орналастырыңыз немесе бір бөлшектің эскиздерін алыңыз.
rebuild-foreign-edge-unplaced = { $node } осі жинақтағы орны әлі белгісіз басқа бөлшектің қыры бойымен өтеді. Екі бөлшекті де орналастырып, қайта құрыңыз.

## qymcad-notice - what is said when a rebuild ends

rebuild-panicked = Қайта құру ішкі ақаудан тоқтады. Модель бұрынғы күйінде көрсетілген. Жобаны сақтап, ақау туралы хабарлаңыз.
rebuild-not-run = Қайта құру орындалмады: { $why }
rebuild-node-failed = Операция құрылмады: { $why }
rebuild-nodes-failed = { $count ->
    [one] Бір операция құрылмады. Себебін тізбектегі қызыл операциядан қараңыз.
   *[other] { $count } операция құрылмады. Себебін тізбектегі қызыл операциялардан қараңыз.
}
rebuild-found-by-place-count = { $count ->
    [one] Бір сілтеме атауы бойынша емес, орны бойынша табылды. Нәтижені тексеріңіз.
   *[other] { $count } сілтеме атауы бойынша емес, орны бойынша табылды. Нәтижені тексеріңіз.
}
# A fault: a grounded part lies inside a sub-assembly a joint moves; $part is its name.
asm-grounded-inside-moving = { $part } бекітілген, бірақ қосылыс жылжытатын ішкі жинақтың ішінде тұр: көршілеріне қатысты қозғалмайды, алайда ішкі жинақпен бірге жылжиды. Оны әлемде қозғалмайтын ету үшін ішкі жинақтың өзін бекітіңіз.
# Said when the rebuild of an edit stopped on an internal fault and the edit was taken back.
session-rebuild-failed-undone = Қайта құру ішкі ақаудан тоқтады, «{ $what }» кері алынды. «Қайтару» оны қайтарады; жобаны сақтап, ақау туралы хабарлаңыз.

## qymcad-session - jobs, files and the clipboard

session-op-done = Орындалды: { $what }
session-projection-ties-dropped = { $name } ішіне проекцияланған қыр енді басқа түрдегі қисық. Оған сәйкес келмейтіндер алынды: { $ties }. Керек болса, қисыққа жаңаларын қойыңыз.
session-undone = Болдырылмады: { $what }
session-redone = Қайтарылды: { $what }
session-sketch-undo-floor = Эскиз тарихында бұдан ертерек қадам жоқ. Одан бұрынғы қадамдарды болдырмау үшін эскизді аяқтаңыз
session-context-left = Өзгертіліп жатқан ішкі жинақ жоқ. Өзгерту одан жоғарғы жинақта жалғасады.
session-context-left-part = Өзгертіліп жатқан бөлшек жоқ. Өзгерту одан жоғарғы жинақта жалғасады.
session-context-gone = Бұл компонент құжатта енді жоқ.
session-context-not-here = Бұл компонент өзгертіліп жатқан жинақта тікелей тұрмайды. Алдымен ол тұрған жинақты ашыңыз.
session-context-at-root = Ең жоғарғы жинақ ашық тұр: шығатын жер жоқ.
session-copy-no-shape = Бөлшектің әлі нақты пішіні жоқ: қайта құруды күтіп, оны қайта енгізіңіз.
session-copy-waiting = Бөлшек көшірілуде. Көшірме дайын болғанда ол пайда болады.
session-copy-busy = Ядро бос емес: бөлшекті сәлден соң қайта енгізіңіз.
session-copy-kernel-refused = Ядро бөлшектің пішінін көшіре алмады.
session-copy-not-written = Бөлшектің торын көшіру мүмкін болмады. Бөлшекті қайта енгізіңіз.
session-copy-overtaken = Бөлшек көшіріліп жатқанда жоба өзгерді, сондықтан бөлшек енгізілмеді. Оны қайта енгізіңіз.
session-sketch-edited = Эскизді өзгерту
session-clip-node = Операция көшірілді
session-clip-geometry = { $count ->
    [one] Бір қисық көшірілді
   *[other] { $count } қисық көшірілді
}
session-clip-geometry-cut = { $count ->
    [one] Бір қисық қиып алынды
   *[other] { $count } қисық қиып алынды
}
session-exported = { $count ->
    [one] Бір дене не қисық
   *[other] { $count } дене не қисық
} { $file } файлына жазылды
session-files-written = Жазылған файлдар: { $count } -> { $folder }
session-ledger-unwritten = Жазылған файлдар тізімі { $folder } ішінде сақталмады: келесі жазуда бағдарлама бұл файлдар туралы одан тыс өзгертілген деп сұрайды.
session-files-not-all = { $why } Оған дейін жазылған файлдар: { $count } ішінен { $written }.
session-export-left-out = { $count ->
    [one] Бір дене
   *[other] { $count } дене
} { $file } файлына енгізілмеді: тордың дәл пішіні жоқ. Оларды тор форматына экспорттаңыз.
session-export-nothing = Бұл форматта жазатын ештеңе жоқ: көрінетін дене де, дәл пішінді дене де, қисық та жоқ.
session-drawing-written = { $format } -> { $file }
session-recovery-looking = Сақталмаған жұмыс ізделуде…
session-recovery-discarding = Сақталмаған жұмыс алып тасталуда…
session-autosave-removing = Автосақтау жойылуда…
session-file-not-imported = { $format } файлдары импортталмайды: жобаны «Файл -> Жобаны ашу…» арқылы ашыңыз, ал бұйымды «Бұйымдар кітапханасынан» кірістіріңіз.
session-file-not-exported = Таңдалғанды { $format } ретінде жазу мүмкін емес. Басқа форматты таңдаңыз.
session-file-named-taken = { $path } файлы бар. Оның үстіне жазу үшін оны толық атымен таңдаңыз; не басқа ат теріңіз.
session-pending-nothing = Жауап күтіп тұрған импорт жоқ.
session-pending-other-answer = Жауап импорттың сұрағына сәйкес келмейді. Қойылған сұраққа жауап беріңіз.
session-import-running = Файл оқылуда…
session-drawing-definitions-only = Сызба ештеңе орналастырмайды, тек блоктарды анықтайды, сондықтан блоктардың өзі көрсетіледі.
session-classify-running = Тордың беттері саналуда…
session-draw-copy-running = Бөлшектің көшірмесі сызылуда…
session-derive-running = Жол есептелуде…
session-part-saving = Бөлшек кітапханаға сақталуда…
session-part-reading = Кітапхана бұйымы оқылуда…
session-part-saved = «{ $title }» бөлшегі кітапханаға сақталды
session-trial-running = Алдын ала көрініс есептелуде…

## qymcad-io - refusals of files

io-not-this-format = Файл { $format } файлы емес. Оның кеңейтуі мазмұнына сәйкес келетінін тексеріңіз.
io-not-read-here = { $format } файлы мұнда оқылмайды. Оны осы түрдегі файлдарға арналған командамен ашыңыз.
io-not-written-here = { $format } файлы мұнда жазылмайды. Осы түрдегі файлдарға арналған команданы пайдаланыңыз.
io-truncated = { $format } файлы өзі жариялаған мазмұнға жетпей аяқталады: ол кесіліп қалған. Файлдың толық көшірмесін алыңыз.
io-broken = { $format } файлында оның форматы айтқан нәрсе жоқ ({ $at }). Файл бүлінген.
io-not-finite = { $format } файлында ақырлы емес сан бар ({ $at }). Файл бүлінген.
io-index-out-of-range = { $format } файлы өзінде жоқ элементке сілтейді ({ $at }). Файл бүлінген.
io-too-deep = { $format } файлының кірістірілуі { $limit } деңгейден терең. Бағдарлама мұндай терең файлды оқымайды.
io-too-many = Файлда бағдарлама қабылдай алатыннан көп { $what } бар: ең көбі { $limit }.
io-empty = { $format } файлында салатын ештеңе жоқ.
io-unknown-unit = { $format } файлы бағдарлама білмейтін бірлікті атайды: «{ $word }».
io-side-file-outside = Оған керек «{ $name }» файлы өз қалтасынан тыс жатыр, сондықтан оқылмайды. Оны файлдың жанына қойыңыз.
io-side-file-missing = Оған керек «{ $name }» файлы жанынан табылмады. Оны сол қалтаға қойып, файлды қайта ашыңыз.
io-mesh-refused = Файлдың торы қабылданбады: { $why }
io-tree-broken = Модель құрылымы { $node } элементінде үйлеспейді: { $why }
io-document-refused = Жоба оқылмады: { $why }
io-empty-over-full = { $count ->
    [one] Дискідегі файлда жұмыс бар (бір жазба),
   *[other] Дискідегі файлда жұмыс бар ({ $count } жазба),
} ал оның үстіне бос құжат жазылар еді. Ештеңе жазылмады.
io-disk = Диск бас тартты: { $why }
io-schema-refused = Жоба ашылмады: { $why }
upgrade-newer = Файлды бағдарламаның жаңарақ нұсқасы жасаған (файл пішімі { $schema }; бұл нұсқа { $current } дейінгі пішімдерді оқиды). Оны сол нұсқада ашыңыз немесе бағдарламаны жаңартыңыз.
upgrade-older = Файлда { $schema } пішімі көрсетілген, ол бағдарламаның кез келген шыққан нұсқасы жазғаннан ерте (оқылатын ең ертесі — { $earliest }). Файл бүлінген немесе басқа бағдарламадан.
upgrade-not-text = { $schema } пішіміндегі жоба бүлінген: оның құжаты мәтін емес.
upgrade-unreadable = { $schema } пішіміндегі жоба оқылмады: { $detail }
upgrade-broken = { $schema } пішіміндегі жоба бүлінген: { $record } жазбасы онда жоқ нәрсеге сілтейді.
upgrade-brought = Жобаны бағдарламаның бұрынғы нұсқасы сақтаған (файл пішімі { $from }), ол { $to } пішіміне келтірілді. Сақтағанда ол жаңа пішімде жазылады.
upgrade-brought-left-out = Жобаны бағдарламаның бұрынғы нұсқасы сақтаған (файл пішімі { $from }), ол { $to } пішіміне келтірілді. Сақталғанның бір бөлігінің бұл нұсқада орны жоқ және көшірілмеді: { $left }.
upgrade-left-body-name = денелердің аттары: { $count }
upgrade-left-body-without-step = оларды құратын қадамы жоқ торлан әкелінген денелер: { $count }
upgrade-left-step-without-body = жойылған денені, құрылым элементін немесе бөлшекті оқитын қадамдар: { $count }
upgrade-left-step-without-profile = эскиз контурлары жойылған қадамдар: { $count }
upgrade-left-dimension = нөлдік немесе рұқсат етілгеннен тыс эскиз өлшемдері: { $count }
upgrade-left-formula = бұл нұсқа оқымайтын формулалар (сандары сақталды): { $count }
upgrade-left-formula-without-place = енді орны жоқ сандардың формулалары: { $count }
upgrade-left-value-name = жоқ немесе бос емес мәндердің аттары: { $count }
upgrade-left-param-name = аттарын формула оқи алмайтын параметрлер: { $count }
upgrade-left-point-at-vertex = төбедегі құрылым нүктелері, орнында қалдырылды: { $count }
upgrade-left-projection-without-body = денесі жойылған проекциялар, қисықтары сақталды: { $count }
upgrade-left-projection-of-later-body = эскизінен кейін құрылған дененің проекциялары, қисықтары сақталды: { $count }
upgrade-left-pattern-without-source = бастапқы қисықтары жойылған эскиз массивтері, көшірмелері сақталды: { $count }
upgrade-left-figure-without-curves = нүктелері не қисықтары жойылған эскиз фигуралары, қалған қисықтары сақталды: { $count }
upgrade-left-sketch-without-face = жойылған беттегі эскиздер, XY-ке қойылды: { $count }
upgrade-left-placed-mark = орны бойынша табылған сілтемелердің белгілері: { $count }
upgrade-left-assembly-record = жойылған нәрсеге тұрған қосқыштар, қосылыстар, жалғаулар мен сілтемелер: { $count }
io-spot-whole = файл тұтасымен
io-spot-element-at = { $kind } { $number }, { $offset }-байт
io-spot-item-at = «{ $kind } { $number }» ішіндегі { $item }-элемент, { $offset }-байт
io-spot-element-on-line = { $line }-жолдағы { $kind }
io-spot-named = { $kind } «{ $name }»
io-spot-line = { $line }-жол
io-spot-byte = { $offset }-байт
io-spot-element = { $kind } { $number }
io-spot-entry = «{ $name }» жазбасы
io-element-vertex = төбе
io-element-transform = түрлендіру
io-element-model-part = модель бөлігі
io-element-triangle = үшбұрыш
io-element-accessor = аксессор
io-element-node = түйін
io-element-buffer = буфер
io-element-object = объект
io-element-component = компонент
io-element-constellation = шоқжұлдыз
io-element-header = тақырып
io-element-curve = қисық
io-count-pieces = бөліктер мен орналасулар
io-count-triangles = үшбұрыш
io-count-curves = қисық
io-count-bytes = бір жазбадағы байт
io-tree-parent-not-before = оның тектік элементі одан бұрын тұрмайды
io-tree-repeat-not-a-piece = ол қайталайтын элемент одан бұрын тұрмайды немесе пішін алып жүрмейді
io-tree-colours-mismatched = онда { $triangles } үшбұрышқа { $colours } түс бар

## qymcad-kernel-port, qymcad-occt - the geometry library

# A refusal of the kernel: the operation that refused, then why.
kernel-refused-in = { $op }: { $why }
kernel-op-process-start = Бағдарламаны іске қосу
kernel-op-exchange-read = Файлды оқу
kernel-op-exchange-write = Файлды жазу
kernel-hole-wider-than-face = { $diameter } тесігі беттен ({ $face }) кең. Тесікті кішірейтіңіз.
kernel-auger-outer-not-above-shaft = { $outer } сыртқы диаметрі біліктен ({ $shaft }) үлкен емес. Сыртқы диаметрді үлкейтіңіз.
kernel-thread-not-of-face = { $nominal } бұрандасы { $face } бетіне сәйкес келмейді. Бетке сай өлшемді не өлшемге сай бетті таңдаңыз.
kernel-thread-too-deep = { $depth } мм бұранда тереңдігі { $radius } мм радиусқа тең не одан асады: Ø{ $dia } үшін { $pitch } қадам тым ірі
kernel-thread-longer-than-face = Ұзындығы { $length } мм бұранда цилиндрден ({ $face } мм) ұзын. Бұранданы қысқартыңыз
kernel-built-without-exceptions = Бағдарламаның бұл нұсқасы сәтсіз модельдеу операциясын ұстай алмайды, сондықтан бір қате пішін оны жұмысты сақтамай жауып тастайды. QymCAD-тың ресми нұсқасын орнатыңыз.

## qymcad-scene - why an item is not shown

scene-hidden-gone = Көрсетілмейді: ол модельде енді жоқ.
scene-hidden-not-built = Көрсетілмейді: ол әлі құрылмаған немесе оның операциясы орындалмады.
scene-hidden-empty = Көрсетілмейді: дене бос.
scene-hidden-consumed = Көрсетілмейді: бұл денені кейінгі операция қамтып алды.
scene-hidden-suppressed = Көрсетілмейді: оның операциясы уақытша өшірулі.
scene-hidden-past-bar = Көрсетілмейді: оның операциясы кері шегіну сызығынан төмен тұр.
scene-hidden-edited-away = Ол құрылған операция өзгертіліп жатқанда көрсетілмейді.
scene-hidden-component-hidden = Көрсетілмейді: ол тұрған компонент жасырылған.
scene-hidden-outside-context = Көрсетілмейді: ол өзгертіліп жатқан компоненттен тыс.
scene-hidden-while-sketching = Эскиз ашық тұрғанда көрсетілмейді.
scene-hidden-by-hand = Жасырылған. Көрсету үшін ағаштағы оның белгісін қойыңыз.
scene-hidden-used-by-operation = Жасырылған: ол бойынша операция жасалған. Көрсету үшін ағаштағы оның белгісін қойыңыз.
scene-hidden-outlines-off = Көрсетілмейді: 3D көріністе эскиздер өшірулі.
scene-hidden-cut-away = Көрсетілмейді: қима оны толығымен кесіп тастайды.
scene-hidden-no-place = Оның көрсетілетін кеңістіктегі орны жоқ.
scene-hidden-aside-for-add-on = Басқа бөлімде жұмыс істеп жатқанда көрсетілмейді. CAD-қа оралу үшін жол жолағындағы оның батырмасын қайта басыңыз.

## qymcad-select - what leaves the selection

select-dropped-gone = Таңдалған элемент модельде енді жоқ және таңдаудан шықты.
select-dropped-not-built = Таңдалған элемент құрылмаған (оның операциясы уақытша өшірулі не кері шегіну сызығынан төмен) және таңдаудан шықты.
select-dropped-split = Таңдалған элемент бөліктерге бөлінді және таңдаудан шықты. Керек бөлікті таңдаңыз.
select-dropped-merged = Таңдалған бет көрші бетпен бірігіп, таңдаудан шықты.
select-dropped-rejoined = Кесілген беттің таңдалған бөлігі қайта бүтін болып, таңдаудан шықты.
select-dropped-unnamed = Таңдалған элементті модельден енді табу мүмкін емес, ол таңдаудан шықты.
select-left-by-tool = { $count ->
    [one] Таңдалған бір элемент бұл құралға сәйкес келмейді және алынбады.
   *[other] Таңдалған { $count } элемент бұл құралға сәйкес келмейді және алынбады.
}

## qymcad-threads

threads-no-service-started = Бағдарлама фондық тапсырмаларының бірін іске қоса алмады. Жадты босату үшін басқа бағдарламаларды жауып, QymCAD-ты қайта іске қосыңыз.

## qymcad - the program window

app-name = QymCAD
commands-search = Команда іздеу
file-filter = { $name } файлдары
recovery-title = Сақталмаған жұмыс табылды
recovery-offer = Күтпеген жерден аяқталған сеанстан сақталмаған жұмыс табылды: { $path }. Жалғастыру үшін оны ашыңыз немесе алып тастаңыз.
recovery-open = Ашу
recovery-discard = Алып тастау

## qymcad-doc - faults of a document, refusals of its structure and values, and of a project file

# A fault of a document, listed when a project file or a change would break it.
fault-id-mismatch = Элемент өзінікі емес нөмірмен сақталған.
fault-id-twice = Екі элементтің нөмірі бірдей.
fault-dangling = Элемент құжатта жоқ басқа элементке сілтейді.
fault-elsewhere-in-sketch = Эскиз элементі басқа эскиздің элементіне сілтейді.
fault-dimension-mismatch = Байланыс пен оның мәні сәйкес емес: өлшемнің мәні жоқ немесе өлшем емес байланыста мән бар.
fault-figure-frame = Фигура қаңқасының қисығы осы фигураның қисықтары арасында жоқ.
fault-spline-too-short = Сплайнда { $found ->
    [one] бір түйін
   *[other] { $found } түйін
} бар, ал кемінде екеуі керек.
fault-offset-dimension = Эквидистантаны басқаратын өлшем қисықтар арасындағы қашықтық емес.
fault-contour-loop = Контур өзін қоршаған контурлар арқылы өз ішінде болып шығады.
fault-free-contour-broken = Еркін контурдың қисықтары контурға тұйықталмайды.
fault-holder-nodes = Эскиз, көмекші элемент немесе компоненттер массиві тізбектің дәл бір операциясына тиесілі болуы керек. Ол тиесілі операциялар саны: { $found }.
fault-timeline-order = Тізбектің реті әр операцияны дәл бір рет атамайды.
fault-reads-later = Элемент тізбекте кейінірек тұрған басқа элементті оқиды.
fault-body-in-assembly = Денені жасайтын не өзгертетін операция жинаққа тиесілі, ал жинақтың өз денесі болмайды.
fault-name-misfiled = { $count ->
    [one] Бет не қыр атауы
   *[other] Беттер не қырлардың { $count } атауы
} қате нөмірмен жазылған.
fault-absorption-dangling = Беттер мен қырлар атауларының кестесі өзінде жоқ атаулардың бірігуін жазады: { $count ->
    [one] бір атау
   *[other] { $count } атау
}.
fault-name-unknown = Сілтемеде құжат білмейтін беттер не қырлар атаулары бар: { $count ->
    [one] бір атау
   *[other] { $count } атау
}.
fault-query-too-deep = Сілтеме тым терең кірістірілген: тереңдігі { $depth }, ал бағдарлама ең көбі { $limit } деңгейді оқиды.
fault-not-finite = Сақталған сан ақырлы емес.
fault-param-name-twice = Екі параметрдің атауы бірдей.
fault-limits-crossed = Қосылыс қозғалысының төменгі шегі жоғарғы шегінен жоғары тұр.
fault-palette-unsound = Бөлшек үшбұрыштарының түстері оның палитрасында жоқ түсті атайды немесе палитра тым үлкен.
fault-root-count = Құжатта бір ең жоғарғы жинақ болады, ал мұнда олар { $found }.
fault-root-not-assembly = Ең жоғарғы компонент жинақ емес, бөлшек.
fault-parent-loop = Компонент өзін қоршаған компоненттер арқылы өз ішінде болып шығады.
fault-tree-too-deep = Компоненттер { $found } деңгейге салынған; құжатта ең көбі 256 болады.
fault-parent-not-assembly = Компонент бөлшектің ішінде тұр. Компоненттер тек жинақтарда тұрады.
fault-of-joint-use = Бір қосылыс не бір ен байланысы үшін жасалған коннекторды олардың дәл біреуі пайдалануы керек. Оны пайдаланатын қосылыстар мен байланыстар саны: { $found }.
fault-joint-same-connector = Қосылыс коннекторды өзімен қосады.
fault-group-too-few = Топтық байланыста { $found ->
    [one] бір компонент
   *[other] { $found } түрлі компонент
} бар, ал кемінде екеуі керек.
fault-width-not-distinct = Ен байланысының екі қабырғасы мен шығыңқы бөлігі үш түрлі коннектор емес.
fault-relation-slots-same = Қатынас қозғалысты өзімен байланыстырады.
fault-relation-joints = Қатынас түрі екі қосылысты байланыстыруы керек жерде бір қосылыстың қозғалыстарын байланыстырады, немесе керісінше.
fault-pattern-parent = Компоненттер массивінің бастапқы компоненті не көшірмесі массивтің жинағында тұрмайды.
fault-pattern-source = Компоненттер массивінің бастапқы компоненті — ең жоғарғы жинақ.
fault-pattern-copies = Компоненттер массивінің көшірмелері қайталанады немесе бастапқы компонентті қамтиды.
fault-pattern-count = Компоненттер массивінде { $found ->
    [one] бір көшірме
   *[other] { $found } көшірме
} бар, ал оның саны бойынша { $expected } керек.
fault-external-own-source = Басқа бөлшекке сілтеме сілтеменің өзі тиесілі бөлшектің геометриясын оқиды.

# Why a project file was not read.
file-not-finite = Жоба файлында ақырлы емес сан бар: { $at }. Файл бүлінген.
file-value-out-of-range = Жоба файлында рұқсат етілген ауқымнан тыс мән бар: { $at }: { $limit }. Файл бүлінген.
file-too-deep = Жоба файлы { $at } жерінде тым терең кірістірілген: бағдарлама ең көбі { $limit } тереңдікті оқиды.
file-broken = Жоба файлы үйлеспейді: { $count ->
    [one] бір ақау табылды
   *[other] { $count } ақау табылды
}. Файл бүлінген.
file-unreadable = Файл осы бағдарламаның жобасы емес немесе бүлінген: { $detail }

# A change refused because the document after it would not hang together.
refused-would-break-document = Өзгеріс жасалмады: ол құжатты бұзар еді ({ $count ->
    [one] бір ақау
   *[other] { $count } ақау
}). Жобаны сақтап, ақау туралы хабарлаңыз.

# A fault of the program found while a change is made.
edit-id-taken = Элемент { $id } нөмірімен қосылды, ал бұл нөмір басқа элементте бар. Ештеңе өзгертілмеді. Жобаны сақтап, ақау туралы хабарлаңыз.

# The step name of undo when a component is saved to the library as a document of its own.
op-save-subtree = Компонентті кітапханаға сақтау

# A reference whose geometry was not found, picked with no place to tell.
ref-not-found = { $what }: геометрия табылмады. Оны қайта таңдаңыз.
# A reference that matched several elements where it names one.
ref-many-found = { $what }: бір элементтің орнына { $count } элемент табылды. Қайта таңдаңыз.
# A reference whose geometry was not found, with where it stood when it was picked.
ref-lost-was-at = { $what }: геометрия табылмады. Таңдалған кезде ол X { $x }, Y { $y }, Z { $z } нүктесінде тұрған. Оны қайта таңдаңыз.

# Refusals of the structure of the document.
structure-cycle = Компонентті өзіне немесе өз ішіндегі компонентке жылжытуға болмайды. Басқа жинақты таңдаңыз.
structure-part-target = Бөлшекте компоненттер болмайды. Жинақты таңдаңыз.
structure-past-the-bar = Бұл кері қайтару сызығынан кейінгіні оқуға немесе құрылғанды оның артына шығаруға әкелер еді. Сызықты соңына жылжытып, қайталаңыз.
structure-root = Ең жоғарғы жинақты жылжытуға не жоюға болмайды.
structure-in-use = { $count ->
    [one] Бұл элементті басқа бір элемент пайдаланады.
   *[other] Бұл элементті басқа { $count } элемент пайдаланады.
} Оны тәуелділерімен бірге жойыңыз немесе алдымен сол пайдалануларды алып тастаңыз.
structure-order-breaks-inputs = Бұл ретте операция өзі оқитын нәрседен бұрын тұрып қалар еді. Басқа орынды таңдаңыз.
structure-gone = Бұл элемент құжатта енді жоқ.

# Refusals of the table of names of faces and edges: faults of the program.
topo-name-collision = Екі бетке не қырға бір атау берілді, оларға сілтеме екіұшты болар еді. Жобаны сақтап, ақау туралы хабарлаңыз.
topo-name-misfiled = Бет не қыр атауы қате нөмірмен жазылды. Жобаны сақтап, ақау туралы хабарлаңыз.

# Refusals of values and parameters.
value-gone = Бұл мән құжатта енді жоқ: оның элементі жойылған.
value-limits-crossed = Төменгі шек { $min } жоғарғы шектен { $max } жоғары тұр. Төменгі шекті жоғарғысынан кіші етіп беріңіз.
value-drive-outside-limits = Мән осы қозғалыстың шектерінен тыс: { $min } мен { $max } аралығы. Шектердің ішіндегі мәнді енгізіңіз немесе шектерді өзгертіңіз.
value-name-taken = «{ $name }» атауы басқа мәнге берілген. Басқа атау таңдаңыз.
value-name-without-value = «{ $name }» мәні жоқ. Оған мән беріңіз немесе басқа атауды пайдаланыңыз.
value-param-keeps-name = «{ $name }» параметрі атауынан айырыла алмайды: атау — параметрдің өзі. Оның орнына параметрді жойыңыз.
value-reads-itself = Формула өзіне қайта оралады: { $chain }. Оны басқа атаулар арқылы жазыңыз.

# Why an item has no place in space.
world-item-gone = Бұл элемент құжатта енді жоқ, сондықтан оның кеңістікте орны жоқ.
world-no-owner = Бұл элемент тізбектің ешбір операциясына тиесілі емес, сондықтан оның кеңістікте орны жоқ.
world-parent-loop = Бұл элементті қоршаған компоненттер бірінің ішінде бірі шеңбер бойымен тұр, сондықтан оның кеңістікте орны жоқ. Құжат бүлінген.

## qymcad-value - refusals of a formula, a name and a range

# A formula typed in a value field.
error-expr-bad-number = «{ $what }» сан емес
error-expr-comma = Мұнда үтір бөлшек бөлікті де, функция аргументтерін де бөлмейді: 1.5 немесе 1,5 деп жазыңыз
error-expr-unit-of-other-quantity = «{ $what }» бұл шамаға сәйкес келмейді: ұзындық — mm, cm, m немесе in, бұрыш — deg

# A name typed for a value or a parameter.
ident-empty = атау бос: атау теріңіз
ident-bad-start = атау «{ $found }» таңбасынан басталмайды: оны әріптен бастаңыз
ident-bad-char = атауда «{ $found }» болмайды: әріптерді, цифрларды және _ пайдаланыңыз

# A number outside the range of its field.
value-below-min = мән кемінде { $min } болуы керек
value-above-max = мән ең көбі { $max } болуы керек

## qymcad-math - how a calculation ended

# A system of equations with no answer: a fault of the program, not of the model.
math-linalg-not-positive-definite = Есептеу жауап бермеді: теңдеулердің жалғыз шешімі жоқ. Ақау туралы хабарлаңыз.
math-linalg-not-finite = Есептеу жауап бермеді: кіріс сан ақырлы емес. Ақау туралы хабарлаңыз.
math-linalg-singular = Есептеу жауап бермеді: теңдеулер бір-біріне тым тығыз тәуелді. Ақау туралы хабарлаңыз.
math-linalg-mismatched = Есептеу жауап бермеді: { $first-rows } x { $first-columns } сандар кестесі { $second-rows } x { $second-columns } кестесіне сәйкес келмейді. Ақау туралы хабарлаңыз.

# An iterative calculation: how it ended.
math-lm-converged = Есептеу жинақталды.
math-lm-steps-spent = Есептеу барлық қадамын жұмсап, жинақталмады. Нәтиже — қол жеткендердің ең жақыны.
math-lm-out-of-time = Есептеуге уақыт жетпеді. Нәтиже — қол жеткендердің ең жақыны.
math-lm-not-finite = Есептеу ақырлы емес санға тап болып, тоқтады. Ақау туралы хабарлаңыз.
math-lm-mismatched = Есептеу тоқтады: { $first-rows } x { $first-columns } сан күтілді, ал { $second-rows } x { $second-columns } берілді. Ақау туралы хабарлаңыз.

## qymcad-solver - what the assembly and the sketch come to when they are solved

# The verdict of the assembly.
assembly-held = Барлық қосылыс орындалды.
assembly-not-held = Барлық қосылыс орындалмады: компоненттер { $residual } алшақ. Олар бұрынғы орнында қалады. Бір-біріне қайшы келетін қосылыстарды не байланыстарды табыңыз.
assembly-stuck = Жинақты шешу мүмкін болмады: есептеу ақырлы емес сандарға жетті. Компоненттер бұрынғы орнында қалады.

# What became of a component dragged with the pointer.
assembly-pull-moved = Компонент жылжыды.
assembly-pull-held = Қосылыстар компонентті орнында ұстап тұр: ешбір еркін қозғалыс оны жақындатпайды.
assembly-pull-grounded = Компонент орнына бекітілген. Оны сүйреу үшін босатыңыз.
assembly-pull-unknown-body = Сүйреліп жатқан компонент шешіліп жатқан жинақта жоқ.

# What of the assembly is left out of the solve; the rest is solved.
assembly-refused-unknown-body = Қосылыс не ен байланысы жинақта жоқ компонентті атайды. Ол есепке алынбайды.
assembly-refused-one-body = Қосылыстың не ен байланысының барлық жағы бір компонентте жатыр. Ол есепке алынбайды. Екінші компонентті таңдаңыз.
assembly-refused-not-of-slot = Қосылысқа оның түрінде жоқ қозғалыс үшін мән не шек берілген. Мән есепке алынбайды.
assembly-refused-loose-relation = Қатынас шешілмейтін қосылысты немесе қосылыста жоқ қозғалысты атайды. Қатынас есепке алынбайды.
assembly-refused-duplicate-body = Бір компонент екі рет берілген. Екіншісі есепке алынбайды.

# The verdict of the sketch.
sketch-solved = Барлық байланыс орындалды.
sketch-not-solved = Барлық байланыс орындалмады: геометрия { $residual } алшақ. Басқаларына қайшы келетін байланысты не өлшемді алып тастаңыз.
sketch-out-of-time = Эскизге уақыт жетпеді: { $count ->
    [one] оның бір бөлігі
   *[other] оның { $count } бөлігі
} соңына дейін шешілмеді. Геометрия — қол жеткендердің ең жақыны.

# Why a part of the sketch has no answer; it is left as it stood.
sketch-part-not-finite = Эскиздің бір бөлігі ақырлы емес сандарға жетіп, бұрынғы күйінде қалдырылды.
sketch-part-radius-not-positive = Радиус нөл немесе одан кіші болып шықты, эскиздің бұл бөлігі бұрынғы күйінде қалдырылды. Оны кішірейтетін өлшемді не байланысты өзгертіңіз.
sketch-part-unwound = Эскиздің бір бөлігін шешу мүмкін болмады, ол бұрынғы күйінде қалдырылды. Эскиздің қалғаны шешілді.

# What of the sketch is left out of the solve.
sketch-refused-unknown-point = Байланыс эскизде жоқ нүктені атайды. Байланыс есепке алынбайды.
sketch-refused-no-radius = Байланысқа радиусы жоқ шеңбердің радиусы керек. Байланыс есепке алынбайды.
sketch-refused-unreadable-spline = Байланыс екіден аз түйіні бар сплайнды атайды. Байланыс есепке алынбайды.
sketch-refused-duplicate-point = Бір нүкте екі рет берілген. Екіншісі есепке алынбайды.
sketch-refused-duplicate-radius = Бір шеңбердің радиусы екі рет берілген. Екіншісі есепке алынбайды.
sketch-refused-radius-without-point = Радиустың эскизде центр нүктесі жоқ. Ол қалай болса, солай қалдырылады.
sketch-refused-point-not-finite = Нүктенің координаттары ақырлы сандар емес. Нүкте ондағы барлық байланыспен бірге есепке алынбайды.

## qymcad-curve2 - refusals of contours, regions, splines, offsets and text

# A chain of curves that should close into a contour.
curve-contour-no-edges = Контурда қисық жоқ.
curve-contour-not-finite = Контурдың { $edge } қисығында ақырлы емес сан бар немесе оның өлшемі жоқ.
curve-contour-whole-among-others = { $edge } қисығы өз-өзіне тұйықталған, контурдың басқа қисықтарымен жалғасатын ұштары жоқ. Оны жеке контур етіңіз.
curve-contour-gap = { $edge } қисығының соңы келесі қисықтың басынан { $gap } қашықта тұр. Олардың ұштарын біріктіріңіз.
curve-contour-not-closed = { $edge } қисығы жанындағы аймақ қисықтар түйіскен жерде тұйықталмайды. Сол жерде түйіскен қисықтарды жылжытыңыз не қайта сызыңыз.

# A curve left out when the regions of a sketch are found.
curve-region-curve-not-finite = Қисықта ақырлы емес сан бар немесе оның өлшемі жоқ, ол аймақтарға кірмейді.
curve-region-curve-out-of-range = Қисық координаттар басынан тым алыс жатыр, ол аймақтарға кірмейді. Оны координаттар басына жақындатыңыз.
curve-region-curve-too-small = Қисық соншалық кішкентай, ол бір нүктеге айналады және аймақтарға кірмейді.

# A spline that cannot be made.
curve-spline-too-few-poles = Сплайнға кемінде төрт басқару нүктесі керек, ал мұнда { $poles }.
curve-spline-knot-count = Сплайнда { $knots ->
    [one] бір параметр түйіні
   *[other] { $knots } параметр түйіні
} бар, ал олар басқару нүктелерінен төртеуге көп болуы керек. Сплайн бүлінген.
curve-spline-not-finite = Сплайнның параметр түйіні не басқару нүктесі ақырлы сан емес. Сплайн бүлінген.
curve-spline-knots-decrease = Сплайнның { $at } параметр түйіні алдыңғысынан кіші. Сплайн бүлінген.
curve-spline-unclamped = Сплайн өзінің шеткі басқару нүктелерінен басталып, сонда аяқталмайды. Сплайн бүлінген.
curve-spline-knot-repeated = Сплайнның { $at } ішкі параметр түйіні төрт рет не одан көп қайталанады, қисық сол жерде үзілер еді. Сплайн бүлінген.
curve-spline-too-few-nodes = Түйіндер арқылы өтетін сплайнға кемінде екі түйін керек, ал мұнда { $nodes }.
curve-spline-not-closed = Сплайн тұйық болуы керек, бірақ өз басына қайта оралмайды.
curve-spline-empty-piece = Сплайнның сұралған бөлігі одан тыс жатыр немесе ұзындығы жоқ.
curve-spline-no-fit = Бұл нүктелер арқылы жалғыз сплайн өтпейді. Бір-бірінің үстінде жатқан нүктелерді алшақтатыңыз.

# Points joined where they fall together.
curve-weld-bad-cell = Нүктелер бірігетін { $cell } қашықтығы нөлден үлкен өлшем емес. Ақау туралы хабарлаңыз.
curve-weld-not-finite = Нүктеде ақырлы емес сан бар.
curve-weld-out-of-range = Нүкте координаттар басынан { $limit } қашықтықтан әрі жатыр. Оны координаттар басына жақындатыңыз.

# An offset of a curve that cannot be laid.
offset-past-radius = Эквидистанта { $radius } радиусқа жетеді: қисықтың бұл жағында ештеңе қалмайды. Қашықтықты радиустан кіші етіп беріңіз.
offset-collapses-to-nothing = Эквидистантадан ештеңе қалмайды: қашықтық қисық көтеретіннен үлкен. Қашықтықты азайтыңыз.
offset-not-finite = Қисық не қашықтық ақырлы сан емес. Қашықтықты қайта теріңіз.

# A text that cannot be outlined.
text-font-unreadable = Қаріп оқылмады: файл қаріп емес немесе онда бұл сызба түрі жоқ. Басқа қаріпті таңдаңыз.
text-missing-glyph = Қаріпте «{ $character }» үшін таңба жоқ. Басқа қаріпті таңдаңыз немесе бұл таңбаны алып тастаңыз.

## qymcad-mesh - refusals of meshes, subdivision cages, cylinders on a mesh and of filling an outline with triangles

# A mesh that cannot be taken.
mesh-too-many-vertices = Торда бағдарлама ұстай алатыннан көп төбе бар ({ $count }).
mesh-too-many-triangles = Торда бағдарлама ұстай алатыннан көп үшбұрыш бар ({ $count }).
mesh-vertex-not-finite = Тордың { $vertex } төбесінде ақырлы емес сан бар. Тор бүлінген.
mesh-vertex-too-far = Тордың { $vertex } төбесі координаттар басынан тым алыс жатыр. Тор бүлінген немесе тым алысқа жылжытылған.
mesh-corner-out-of-range = Тордың { $triangle } үшбұрышы { $corner } төбені атайды, ал торда { $vertices ->
    [one] бір төбе
   *[other] { $vertices } төбе
} бар. Тор бүлінген.
mesh-normals-mismatched = Торда { $vertices ->
    [one] бір төбеге
   *[other] { $vertices } төбеге
} { $normals ->
    [one] бір нормаль
   *[other] { $normals } нормаль
} берілген. Тор бүлінген.
mesh-triangle-out-of-range = Тордың беті { $triangle } үшбұрышты атайды, ал торда { $triangles ->
    [one] бір үшбұрыш
   *[other] { $triangles } үшбұрыш
} бар. Тор бүлінген.
mesh-empty-face = Тордың бір бетінде бірде-бір үшбұрыш жоқ. Тор бүлінген.
mesh-map-singular = Жылжыту торды жазық етіп жаншиды немесе онда ақырлы емес сан бар. Масштаб пен жылжытуды тексеріңіз.

# A mesh cut by a plane into two.
mesh-split-plane-misses = Жазықтық торды кеспейді: ол түгелдей бір жағында жатыр. Жазықтықты жылжытыңыз.
mesh-split-stopped = Торды кесу тоқтатылды.

# A subdivision cage that cannot be taken.
mesh-cage-too-many-points = Бөлінген қаңқада бағдарлама ұстай алатыннан көп нүкте бар ({ $count }). Оны азырақ рет бөліңіз.
mesh-cage-point-not-finite = Қаңқаның { $point } нүктесінде ақырлы емес сан бар.
mesh-cage-too-few-corners = Қаңқаның { $face } бетінде { $corners ->
    [one] бір бұрыш
   *[other] { $corners } бұрыш
} бар, ал бетке кемінде үшеуі керек.
mesh-cage-corner-out-of-range = Қаңқаның { $face } беті { $corner } нүктені атайды, ал қаңқада { $points ->
    [one] бір нүкте
   *[other] { $points } нүкте
} бар.

# A cylinder found on the triangles of a mesh.
mesh-cylinder-triangle-out-of-range = Бет { $triangle } үшбұрышты атайды, ал торда { $triangles ->
    [one] бір үшбұрыш
   *[other] { $triangles } үшбұрыш
} бар.
mesh-cylinder-too-few-triangles = Цилиндрде { $found ->
    [one] тек бір үшбұрыш
   *[other] тек { $found } үшбұрыш
} жатыр, ал кемінде үшеуі керек. Үлкенірек дөңгелек аймақты таңдаңыз.
mesh-cylinder-on-the-axis = Үшбұрыштар осьтің өзінде жатыр немесе жиектің радиусы жоқ. Тордың дөңгелек аймағын таңдаңыз.
mesh-cylinder-no-length = Үшбұрыштар жиектің екі жағында бірдей жатыр, сондықтан ось бойындағы бағытты анықтау мүмкін емес. Жиектің бір жағындағы аймақты таңдаңыз.

# An outline with holes filled with triangles; the outline or a hole is named first.
mesh-ring-outer = Сыртқы контур
mesh-ring-hole = { $number }-тесік
mesh-triangulate-too-few-points = { $ring }: { $points ->
    [one] бір бөлек нүкте
   *[other] { $points } бөлек нүкте
}, ал кемінде үшеуі керек.
mesh-triangulate-not-finite = { $ring }: нүктеде ақырлы емес сан бар.
mesh-triangulate-no-area = { $ring }: нүктелер бір түзуде жатыр және аудан қамтымайды.
mesh-triangulate-hole-outside = { $number }-тесік сыртқы контурдың ішінде жатпайды.
mesh-triangulate-hole-not-bridged = { $number }-тесік сыртқы контурды немесе басқа тесікті қиып өтеді.
mesh-triangulate-crossing = Сыртқы контур не тесік өзін немесе басқасын қиып өтеді.

## qymcad-meshfit - recognising the surfaces of a mesh

meshfit-stopped = Тормен жұмыс тоқтатылды.
meshfit-nothing-left = Тануға бет қалмады: { $dropped ->
    [one] тордың жалғыз үшбұрышының ауданы жоқ.
   *[other] тордың барлық { $dropped } үшбұрышының ауданы жоқ немесе олар бірін-бірі қайталайды.
}
meshfit-free-form = Бұл беттерден құралған бөлшек емес, еркін пішін: бедер, скан немесе ою. Ол шамамен { $regions } қырға бөлінер еді, ондай денемен жұмыс істеу мүмкін емес. Торды «Өңдеуге» сол күйінде әкеліңіз. Егер бұл бәрібір бөлшек болса, «Жеңілдету» немесе «Төзімділік» мәнін үлкейтіңіз.

## qymcad-kernel-port - what the geometry kernel answers

# A fillet or chamfer refusal: every edge picked is a smooth joint of an earlier fillet.
kernel-all-edges-smooth = Таңдалған барлық қырлар ертеректегі дөңгелектеулердің тегіс түйістері: дөңгелектейтін не фаска алатын ештеңе жоқ. Өткір қырларды таңдаңыз.
# A revolve refusal: the axis does not lie in the plane of the profile.
kernel-axis-across-profile-plane = Айналу осі профиль жазықтығында жатпайды. Эскиз жазықтығындағы осьті таңдаңыз.
# A fillet or chamfer refusal; $scope is kernel-scope-every-edge or kernel-scope-these-edges.
kernel-blend-not-built = Бұл өлшемде { $scope } дөңгелектеу не фаска алу мүмкін емес: { $why }{ $named ->
        [0] { "" }
        [one] , бір қырда
       *[other] , қырларда: { $named }
    }. { $builds }
# Part of kernel-blend-not-built: the largest share of the size asked that builds.
kernel-blend-builds-at = Берілген өлшемнің { $percent } % кезінде құрылады: өлшемді кішірейтіңіз не азырақ қыр таңдаңыз.
# Part of kernel-blend-not-built: no smaller size was found that builds.
kernel-blend-builds-smaller = Өлшемді кішірейтіңіз не азырақ қыр таңдаңыз.
kernel-blend-stage-unsaid = ядро себебін айтпады
kernel-blend-stage-no-start = беттер мұндай үлкен дөңгелектеуді сыйдырмайды
kernel-blend-stage-walk-stopped = дөңгелектеу қыр бойында үзілді
kernel-blend-stage-twisted = дөңгелектеу беті бұралып шықты
kernel-blend-stage-corner = дөңгелектеулер түйіскен төбеде қосылмайды
kernel-blend-stage-not-sound = шыққан дене тұтас емес
kernel-blend-stage-over-ceiling = шыққан дене беттерді бастапқы дене рұқсат еткеннен үлкен саңылаумен ұстайды
kernel-blend-stage-crossing = көрші қырлардың дөңгелектеулері бір-бірін қиып өтеді
kernel-blend-stage-face-eaten = дөңгелектеулер толық жейтін бетте түйіседі де, тұтас дене қалдырмайды
# A fillet or chamfer fault: the result stands past the body it was made from.
kernel-blend-past-body = Дөңгелектеуден кейінгі дене бастапқы денеден { $beyond } шығып кетті, мұндай нәтиже жарамсыз. Басқа өлшемді байқап көріңіз не бір мезгілде азырақ қырды дөңгелектеңіз.
# A fillet or chamfer fault: an edge lies on the seam of a round face.
kernel-blend-seam-stuck = Қыр дөңгелек беттің тігісінде жатыр, онда дөңгелектеу не фаска құрылмайды. Қырларды кішірек топпен таңдаңыз не өлшемді өзгертіңіз.
# A fillet or chamfer fault: the result has an impossible volume, in mm^3.
kernel-blend-volume-wrong = Дөңгелектеуден кейінгі дененің көлемі мүмкін емес болып шықты ({ $before } -> { $after } мм³). Басқа өлшемді байқап көріңіз не бір мезгілде азырақ қырды дөңгелектеңіз.
# A fillet or chamfer refusal: the body has no edges at all.
kernel-body-has-no-edges = Денеде дөңгелектеуге не фаска алуға қыр жоқ.
# An operation fault: a body it reads is not built; $input is one of kernel-input-*.
kernel-body-not-held = Бұл операцияға керек дене құрылмаған: { $input }. Оны құратын операцияны түзетіңіз.
# An operation fault: the result is not a sound solid.
kernel-broken-solid = Нәтиже бүтін дене емес, оны түзету мүмкін болмады. Басқа өлшемді байқап көріңіз не операцияны көршілес дөңгелектеулер мен фаскалардан бұрын қойыңыз.
# A chamfer refusal: the leg is larger than a face beside the edge.
kernel-chamfer-too-big = { $named ->
        [0] { $leg } фаска катеті қыр жанындағы беттен үлкен
        [one] { $leg } фаска катеті бір қыр жанындағы беттен үлкен
       *[other] { $leg } фаска катеті қырлар жанындағы беттен үлкен: { $named }
    }: { $takes }.
kernel-chamfer-takes-up-to = фаска салынатын ең үлкен катет — { $leg }. Катетті кішірейтіңіз
kernel-chamfer-takes-smaller = катетті кішірейтіңіз
# A draft refusal: one face cannot be tilted from this neutral plane.
kernel-draft-face-cannot-tilt = Беттердің бірін бұл бейтарап жазықтықтан { $angle }° еңкейту мүмкін емес. Кішірек бұрыш не басқа бейтарап бет алыңыз.
# A draft refusal: the faces cannot be tilted at this angle.
kernel-draft-failed = Беттер { $angle }° еңкеймейді. Әдетте жұқа қабырға кедергі келтіреді: еңісті қабықтан бұрын қолданыңыз не кішірек бұрыш алыңыз.
# A refusal: none of the edges picked is on the body; $held is how many named edges the body has.
kernel-edges-not-found = { $asked ->
        [one] Таңдалған қыр денеде енді жоқ
       *[other] Таңдалған { $asked } қырдың бірде-біреуі денеде енді жоқ
    }: тізбектегі жоғарырақ операция денені өзгертті. { $held ->
        [0] Сол операцияны түзетіп, қырларды қайта таңдаңыз.
       *[other] Қырларды қайта таңдаңыз.
    }
# An operation refusal: it produced nothing.
kernel-empty-result = Операция ештеңе құрмады. Оның мәндерін және ол қолданылатын денелерді тексеріңіз.
# Дөңгелету бас тартуы: бұрыштар төбелерден мұндай шегініспен тұрмайды.
kernel-corner-setback-not-built = Бұрыштар { $setback } шегініспен тұрмайды: бұрыштағы ең үлкен радиустан не катеттен жақын немесе бұрыш жанындағы қырдан әрі олар сыймайды. Ең үлкен радиустан не катеттен үлкен, қырлардан қысқа шегініс беріңіз немесе «Бұрыштарда шегініс» белгісін алыңыз, не «Жазық» түйісу бұрышын таңдаңыз.
# A chamfer refusal: the reference face borders none of the edges.
kernel-chamfer-reference-apart = Тірек беті фасканың бірде-бір қырына жанаспайды. Қыр жанындағы бетті таңдаңыз немесе тірек бетін алыңыз.
# A chamfer refusal: the angle runs the bevel past the other face of an edge.
kernel-chamfer-angle-open = { $angle } бұрышында фаска қырдың екінші бетіне жетпейді. Бұрышты { $most } мәнінен кіші етіп беріңіз.
kernel-full-round-not-found = Толық дөңгелетуге бойымен бір бағытта жүретін екі жазық беттің арасындағы жазық бет керек, қаттылық қабырғасының үсті сияқты: сондай қабырғаның ортаңғы бетін таңдаңыз.
# A fillet refusal: the faces of an edge rounded by a chord meet smoothly along it.
kernel-chord-faces-tangent = Қырдың беттері оның бойында тегіс түйіседі: ондағы дөңгелектеу хорда енінде бола алмайды. Бұл қырды радиуспен дөңгелектеңіз немесе алып тастаңыз.
kernel-chord-tilt-past-faces = Хорда қырдың беттері орын қалдырғаннан әрі көлбетілген: оның бір катеті ештеңеге жатпайды. Көлбеуді азайтыңыз.
# A fillet refusal: two radii given along one chain of tangent edges.
kernel-fillet-radii-along-one-chain = Бірін-бірі тегіс жалғастыратын қырларға әртүрлі радиус берілген: мұндай тізбек бір радиуспен дөңгелектеледі. Оның қырларына бір радиус беріңіз немесе оларды бөлек операциялармен дөңгелетіңіз.
kernel-chamfer-sizes-along-one-chain = Бір-бірін бірқалыпты жалғастыратын қырларға фасканың әртүрлі өлшемі берілген: мұндай тізбек бір өлшеммен кесіледі. Оның қырларына бір өлшем беріңіз не фаскаларды бөлек операциялармен жасаңыз.
# A chamfer refusal: its bevels mitred at a corner were not built there.
kernel-chamfer-mitre-not-built = Қиғаш бұрышқа түйісетін фаска қырлары түзу немесе беттерінің осі айналасындағы доға болып, бәрі бір жаққа не екеуі бір жаққа, бір түзуі екінші жаққа бағытталып, қиғаш жазық бетте аяқталатын жерде салынады. Басқа түйісу бұрышын таңдаңыз немесе бұл қырлардың фаскасын бөлек жасаңыз.
# Бас тарту: нәтиже тек рұқсат етілгеннен үлкен саңылаулар қалдырған жөндеуден кейін ғана жарамды болды.
kernel-tolerance-over-ceiling = Нәтиже тек { $tolerance } мкм дейінгі саңылаулармен тұрады, ал нәтижеге { $ceiling } мкм-ден аспайтын саңылау рұқсат. Өлшемді өзгертіңіз немесе басқаша құрыңыз.
kernel-body-too-loose = Дененің қырлары { $tolerance } мкм-ге дейін алшақ, ал операция { $ceiling } мкм-ден артық оқымайды. Денені жөндеңіз немесе оны кішірек рұқсатпен қайта импорттаңыз.
# An extrude refusal: the face it should reach up to is behind its start.
kernel-face-not-ahead = Созу жетуге тиіс бет профильдің алдында жатпайды. Созу бағытындағы бетті таңдаңыз не бағытты аударыңыз.
# A refusal: none of the faces picked is on the body; $held is how many named faces the body has.
kernel-faces-not-found = { $asked ->
        [one] Таңдалған бет денеде енді жоқ
       *[other] Таңдалған { $asked } беттің бірде-біреуі денеде енді жоқ
    }: тізбектегі жоғарырақ операция денені өзгертті. { $held ->
        [0] Сол операцияны түзетіп, беттерді қайта таңдаңыз.
       *[other] Беттерді қайта таңдаңыз.
    }
# An operation fault inside the geometry library.
kernel-fault = Геометрия ішкі ақауға байланысты құрылмады. Жобаны сақтап, ақау туралы хабарлаңыз.
# A refusal of every door: the geometry kernel did not start on this machine.
# An import refusal: the file is not there.
kernel-file-missing = Файл табылмады: { $path }. Оның әлі сол қалтада екенін тексеріңіз.
# An import refusal; $format is kernel-format-step or kernel-format-iges.
kernel-file-not-readable = Файл { $format } ретінде оқылмайды. Файлдың бүтін екенін және шынымен осы пішімде екенін тексеріңіз.
# An import refusal: the file was read and holds no shape.
kernel-file-nothing-inside = { $format } файлында импорттайтын геометрия жоқ.
# A fillet refusal: each edge takes the radius alone, not together.
kernel-fillet-edges-one-by-one = { $radius } дөңгелектеу бұл қырларда тек бір-бірден алынады: көрші дөңгелектеулер қиылысады. Радиусты кішірейтіңіз не қырларды бөлек операциялармен дөңгелектеңіз.
# A fillet refusal; $takes is kernel-fillet-takes-up-to, -nothing or -no-radius, $smooth the smooth joints passed over.
kernel-fillet-radius-too-big = { $edges ->
        [one] { $radius } дөңгелектеу бір қырда алынбайды
       *[other] { $radius } дөңгелектеу { $edges } қырда алынбайды
    }: { $takes }.{ $smooth ->
        [0] { "" }
        [one] { " " }Ертеректегі дөңгелектеудің бір тегіс түйісі өткізілді.
       *[other] { " " }Ертеректегі дөңгелектеулердің { $smooth } тегіс түйісі өткізілді.
    }
# Part of kernel-fillet-radius-too-big: the edges take no radius at all.
kernel-fillet-takes-nothing = олар ешқандай радиус алмайды: ұштары ертеректегі дөңгелектеудің тегіс түйісіне тіреледі. Бұл қырларды таңдаудан алып тастаңыз не алдымен көршілерін дөңгелектеңіз
kernel-fillet-takes-no-radius = ядро оларға берілгеннен әлдеқайда кіші бірде-бір радиус та тұрғызбайды. Бұл қырларды таңдаудан алып тастаңыз не оларды бөлек дөңгелектеумен дөңгелектеңіз
# Part of kernel-fillet-radius-too-big: the largest radius the edges take.
kernel-fillet-takes-up-to = олар алатын ең үлкен радиус { $radius }. Радиусты кішірейтіңіз
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-iges = IGES
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-step = STEP
# A helical feature refusal; $stage is one of kernel-helix-stage-*.
kernel-helix-not-built = Бұрандалы элемент құрылмады: { $stage }. Қадамды, тереңдікті не профильді өзгертіңіз.
# A helical feature refusal: the profile reaches past the axis.
kernel-helix-profile-past-axis = Профиль осьтен асып кетеді: ол кесілетін радиустан тереңірек. Тереңдікті радиустан кіші етіңіз.
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-cap = шеткі бет тұйықталмады
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-face = көрші екі бағыттаушы бет құрамады
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-pipe = профильді бұранда сызығы бойымен жүргізу мүмкін болмады
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-profile = профиль бұранда сызығының басында тұйық контур болып қалмады
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-rail = бұрандалы бет-қабаттың бағыттаушысы құрылмады
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-sew = беттер тұйық денеге тігілмеді
# A helical feature refusal: the helix is too short to build.
kernel-helix-too-short = Бұранда сызығы құруға тым қысқа. Ұзындықты арттырыңыз.
# Part of kernel-body-not-held: which body is missing.
kernel-input-asked = сұрақ қойылған дене
# Part of kernel-body-not-held: which body is missing.
kernel-input-join = пластина қосылатын дене
# Part of kernel-body-not-held: which body is missing.
kernel-input-path-body = траектория қырлары бар дене
# Part of kernel-body-not-held: which body is missing.
kernel-input-sheet = тігілетін парақ
# Part of kernel-body-not-held: which body is missing.
kernel-input-source = операция қолданылатын дене
# Part of kernel-body-not-held: which body is missing.
kernel-input-surface = беттерді ауыстыратын бет-қабат
# Part of kernel-body-not-held: which body is missing.
kernel-input-tool = құрал-дене
# A loft refusal: fewer than two sections are given.
kernel-loft-needs-two-sections = { $given ->
    [0] Лофтқа кемінде екі қима керек, ал бірде-біреуі таңдалмаған. Қима эскиздерін ретімен таңдаңыз.
    [1] Лофтқа кемінде екі қима керек, ал тек біреуі таңдалған. Тағы бір қима эскизін таңдаңыз.
   *[other] Лофтқа кемінде екі қима керек, ал { $given } қима таңдалған. Қима эскиздерін қайта таңдаңыз.
}
# A loft refusal: no surface runs through the sections.
kernel-loft-not-built = Бұл қималар арқылы бет-қабат жүргізу мүмкін болмады. Қималардың тұйық екенін, ретімен тұрғанын және бір-біріне қатысты бұралмағанын тексеріңіз.
# A mesh recognition refusal; $stage is one of kernel-recognise-stage-*.
kernel-mesh-not-recognised = Торды дәл беттерге тану мүмкін болмады: { $stage }. Оны сол күйінде, жазық беттерден тұратын дене ретінде импорттаңыз.
# A mesh that is no part; $faces is a count.
kernel-mesh-free-form = Бұл беттерден құралған бөлшек емес, еркін пішін: бедер, скан немесе ою. Ол шамамен { $faces } қырға бөлінер еді, ондай денемен жұмыс істеу мүмкін емес. Торды «Өңдеуге» сол күйінде әкеліңіз. Егер бұл бәрібір бөлшек болса, «Жеңілдету» немесе «Төзімділік» мәнін үлкейтіңіз.
# A mesh refusal: the triangles do not sew into a closed body.
kernel-mesh-not-sewn = Торды тұйық денеге тігу мүмкін болмады: көбіне онда тесіктер не байланыспаған үшбұрыштар болады. Торды түзетіңіз не оны тор ретінде импорттаңыз.
# A mirror refusal: a hollow body mirrored about its own face and kept with its image.
kernel-mirror-of-hollow-body = Өз бетіне қатысты айналанып, бейнесімен бірге қалдырылған қуыс дене ішінде артық қабырғалар қалдырады. Денені қабықтан бұрын айналаңыз не басқа жазықтықты таңдаңыз.
# Part of kernel-nothing-named: what was to be selected.
kernel-named-boundary-edges = шекара қырлары
# Part of kernel-nothing-named: what was to be selected.
kernel-named-copies = көшірмелердің орындары
# Part of kernel-nothing-named: what was to be selected.
kernel-named-edges = қырлар
# Part of kernel-nothing-named: what was to be selected.
kernel-named-faces = беттер
# Part of kernel-nothing-named: what was to be selected.
kernel-named-path-edges = траектория қырлары
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sheets = тігілетін парақтар
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sites = тесіктердің орындары
# An operation refusal: it needs a solid and the body is a surface.
kernel-needs-solid = Бұл операция тұтас денемен жұмыс істейді, ал мұнда бет-қабат. Алдымен бет-қабатқа қалыңдық беріңіз.
# An operation refusal: it works on a body and there is none.
kernel-needs-source-body = Операция денеге қолданылады, ал дене әлі жоқ. Алдымен дене жасаңыз.
# A profile operation refusal: there is no profile.
kernel-no-profile = Құратын профиль жоқ. Эскиздің тұйық контурын таңдаңыз.
# An operation refusal: a size is zero or below; $size is one of kernel-size-*.
kernel-not-above-zero = Мән нөлден үлкен болуы керек: { $size }.
# A display fault: the body could not be turned into triangles for the view.
kernel-not-tessellated = Денені көрсетуге дайындау мүмкін болмады. Жобаны сақтап, ақау туралы хабарлаңыз.
# A warning on a built fillet or chamfer: some edges were left out.
kernel-note-edges-dropped = { $dropped ->
    [one] { $asked } қырдың біреуі алынбады және өткір қалды, қалғаны жасалды. Басқа қырларды не басқа өлшемді таңдау үшін операцияны екі рет шертіңіз.
   *[other] { $asked } қырдың { $dropped } қыры алынбады және өткір қалды, қалғаны жасалды. Басқа қырларды не басқа өлшемді таңдау үшін операцияны екі рет шертіңіз.
}
# A warning on an imported body; $why is the refusal that kept it from being cleaned.
kernel-note-kept-as-it-came = Импортталған денені ретке келтіру мүмкін болмады, ол файлдан келген күйінде қалды. { $why }
# A warning on a built body: it was built a hair short of the size asked; $by is the share.
kernel-note-stepped-back = Өлшем дәл құрылмайды, сондықтан дене сәл кішірек құрылды ({ $parts } бөліктің бір бөлігіне). Нәтижені тексеріңіз.
# A warning on a built body: a rounding ran out to nothing at an end; $percent is the share of the end edge.
kernel-note-ran-out = Дөңгелектеу өз радиусында аяқтала алмады, сондықтан соңғы қырдың { $percent } % дейінгі бөлігінде жоққа шығады. Нәтижені тексеріңіз.
kernel-note-inner-rounding-sharp = Қабырға өзі қамтитын дөңгелектеуден жұқа, сондықтан { $edges } ішкі қыр үшкір қалды: оларды радиустың қалдығымен дөңгелектеу құрылмады. Қабырғаны дөңгелектеуден қалыңдатыңыз не сол қырларды өзіңіз дөңгелектеңіз.
kernel-note-kept-on-surface = Қырлар бойымен дөңгелектеу { $contours } { $contours ->
    [one] ұшын
   *[other] ұшын
} сол жердегі беттерде тұйықтай алмады, сондықтан { $contours ->
    [one] бұл контур
   *[other] бұл контурлар
} беттердің қырларынан әрі олардың бетімен салынды. Дөңгелектеудің ұшын тексеріңіз; оны қайта ашып қолданыңыз, сонда дөңгелектеу өзі таңдайды, не «Бетті сақтау» белгілеңіз.
# A warning on the bodies of a split: a mesh is open where the plane cuts it; $ends is how many places its walls end at.
kernel-note-cut-left-open = Жазықтық кесетін жерде тор ашық, сондықтан кесік жабылмады (контурда { $ends ->
    [one] { $ends } үзік
   *[other] { $ends } үзік
}). Жазықтықты тесіктен әрі жылжытыңыз немесе торды жөндеңіз.
# A warning on a body made of a mesh: it is a skin with holes, not a solid; $sides is how many of its sides one face alone
# stands at.
kernel-note-left-open = Дене тұйықталмады: { $sides ->
    [one] { $sides } жағы ашық қалды
   *[other] { $sides } жағы ашық қалды
}, ол қызылмен белгіленген. Қатты дене керек операциялар онымен істемейді. Тордың тесіктерін жабыңыз не басқа дәлдік таңдаңыз.
# An operation refusal: it was to add material and added none; volumes in mm^3.
kernel-nothing-added = Операция материал қоспады ({ $before } -> { $after } мм³). Операция мәндерін және оның денеге қатысты орнын тексеріңіз.
# An intersection refusal: the bodies share no volume.
kernel-nothing-in-common = Денелердің ортақ көлемі жоқ: олар бөлек тұр не тек жанасады. Басқа денені не операцияның басқа түрін таңдаңыз.
# A pattern of features refusal: what a feature changed of its body is not found.
kernel-feature-change-not-found = Элементтің бұл денеде нені өзгерткені табылмады, сондықтан оны қайталау мүмкін емес. Бүкіл дененің массивін жасаңыз.
# An operation refusal: nothing was selected for it; $what is one of kernel-named-*.
kernel-nothing-named = Операция үшін ештеңе таңдалмаған: { $what }. Оларды таңдап, қайта қолданыңыз.
# An operation refusal: it was to remove material and removed none; volumes in mm^3.
kernel-nothing-removed = Операция материал алмады ({ $before } -> { $after } мм³): құрал денеге кірмейді. Құралдың қайда тұрғанын және қаншалықты тереңге баратынын тексеріңіз.
# An export refusal: the tree to write is empty.
kernel-nothing-to-write = Жазатын ештеңе жоқ: экспортта бірде-бір дене жоқ. Экспортталатын денелерді таңдап, қайталаңыз.
# A face offset refusal: a round face moved to or past its axis.
kernel-offset-past-radius = Өз осіне қарай радиусқа ({ $radius }) не одан көп ығыстырылған дөңгелек бет осьте түйісіп, теріс айналады. { $radius }-ден кіші қашықтық беріңіз не басқа жаққа ығыстырыңыз.
# The name of the operation a refusal was given for.
kernel-op-ask = Модельді өлшеу
# The name of the operation a refusal was given for.
kernel-op-boolean = Денелерге буль операциясы
# The name of the operation a refusal was given for.
kernel-op-chamfer = Фаска алу
# The name of the operation a refusal was given for.
kernel-op-copy-faces = Беттерді көшіру
# The name of the operation a refusal was given for.
kernel-op-draft = Беттерді еңкейту
# The name of the operation a refusal was given for.
kernel-op-fillet = Қырларды дөңгелектеу
# The name of the operation a refusal was given for.
kernel-op-from-mesh = Тордан дене жасау
# The name of the operation a refusal was given for.
kernel-op-helical = Бұрандалы элемент құру
# The name of the operation a refusal was given for.
kernel-op-hole = Тесік бұрғылау
# The name of the operation a refusal was given for.
kernel-op-land-import = Импортталған денені орналастыру
# The name of the operation a refusal was given for.
kernel-op-load-bodies = Геометрияны жүктеу
# The name of the operation a refusal was given for.
kernel-op-loft = Лофт құру
# The name of the operation a refusal was given for.
kernel-op-mirror = Денені айналау
# The name of the operation a refusal was given for.
kernel-op-move = Денені жылжыту
# The name of the operation a refusal was given for.
kernel-op-offset-faces = Беттерді ығыстыру
# The name of the operation a refusal was given for.
kernel-op-patch = Жамау құру
# The name of the operation a refusal was given for.
kernel-op-pattern = Массив құру
# The name of the operation a refusal was given for.
kernel-op-feature-pattern = Элементтер массивін құру
# The name of the operation a refusal was given for.
kernel-op-primitive = Примитив құру
# The name of the operation a refusal was given for.
kernel-op-prism = Созу
# The name of the operation a refusal was given for.
kernel-op-push-face = Бетті жылжыту
# The name of the operation a refusal was given for.
kernel-op-recognise = Торды тану
# The name of the operation a refusal was given for.
kernel-op-remove-faces = Беттерді алып тастау
# The name of the operation a refusal was given for.
kernel-op-replace-faces = Беттерді ауыстыру
# The name of the operation a refusal was given for.
kernel-op-revolve = Айналдыру
# The name of the operation a refusal was given for.
kernel-op-save-bodies = Геометрияны сақтау
# The name of the operation a refusal was given for.
kernel-op-shell = Қабық жасау
# The name of the operation a refusal was given for.
kernel-op-split-body = Денені бөлу
# The name of the operation a refusal was given for.
kernel-op-split-faces = Беттерді бөлу
# The name of the operation a refusal was given for.
kernel-op-stitch = Парақтарды тігу
# The name of the operation a refusal was given for.
kernel-op-sweep = Траектория бойымен созу
# The name of the operation a refusal was given for.
kernel-op-take-solid = Бірнеше денеден бірін алу
# The name of the operation a refusal was given for.
kernel-op-tessellate = Көрсетуге дайындау
# The name of the operation a refusal was given for.
kernel-op-thicken = Қалыңдату
# The name of the operation a refusal was given for.
kernel-op-trim = Қию
# A patch refusal: too few boundary edges are on the body to close the boundary.
kernel-patch-boundary-open = { $found ->
    [0] Шекараның { $asked } қырының бірде-біреуі денеде жатпайды, ал тұйық емес шекара жамауды шектемейді. Тұйық шекараның қырларын қайта таңдаңыз.
    [one] Шекараның { $asked } қырының тек біреуі денеде жатыр, ал тұйық емес шекара жамауды шектемейді. Тұйық шекараның қырларын қайта таңдаңыз.
   *[other] Шекараның { $asked } қырының тек { $found } қыры денеде жатыр, ал тұйық емес шекара жамауды шектемейді. Тұйық шекараның қырларын қайта таңдаңыз.
}
# A patch refusal: no face spans these edges.
kernel-patch-not-built = Бұл қырларға бет-қабат тартылмайды. Бір тұйық шекара құрайтын қырларды таңдаңыз.
# A sweep refusal; $fault is one of kernel-path-not-joined, kernel-path-no-start-direction, kernel-path-too-short.
kernel-path-broken = Созу траекториясы жарамсыз: { $fault }. Траекторияны қайта көрсетіңіз.
# A sweep refusal: the edges of the path do not join into one chain.
kernel-path-edges-apart = Траектория қырлары ұшы-ұшымен бір тізбекке қосылмайды. Бірінен соң бірі жалғасатын қырларды таңдаңыз.
# A sweep refusal: edges of the path are no longer on the body.
kernel-path-edges-lost = { $lost ->
    [one] Траекторияның бір қыры денеде енді жоқ: дене онсыз қайта құрылды. Траектория қырларын қайта көрсетіңіз.
   *[other] Траекторияның { $lost } қыры денеде енді жоқ: дене оларсыз қайта құрылды. Траектория қырларын қайта көрсетіңіз.
}
# Part of kernel-path-broken: the first piece of the path has zero length.
kernel-path-no-start-direction = оның бірінші бөлігінің ұзындығы нөл, сондықтан басында бағыты жоқ
# Part of kernel-path-broken: the curves of the path do not join.
kernel-path-not-joined = оның қисықтары ұшы-ұшымен бір тізбекке қосылмайды
# Part of kernel-path-broken: the path is too short.
kernel-path-too-short = ол тым қысқа
# A split refusal: the plane crosses no face of the body.
kernel-plane-crosses-no-face = Жазықтық дененің бірде-бір бетін қиып өтпейді. Жазықтықты денені кесетіндей етіп жылжытыңыз.
# A thicken refusal: the plate did not join the body.
kernel-plate-not-joined = Пластина денемен қосылмады. Беттің денеге тиетінін және қалыңдық дұрыс жаққа бағытталғанын тексеріңіз.
# A revolve refusal: the profile crosses the axis.
kernel-profile-crosses-axis = Профиль айналу осін қиып өтеді. Профильді осьтен алыстатыңыз не оське жанасатын қиманың жартысын сызыңыз.
# A profile operation refusal: the profile does not close into a face.
kernel-profile-not-closed = Профиль бетке тұйықталмайды. Эскиздегі контурды тұйықтаңыз.
# A push of a face refusal: a curved face moves only between flat neighbours.
kernel-push-curved-face = Қисық бет тек жазық көршілер арасында жылжиды. Жазық бетті не жазық беттер арасындағы қисық бетті таңдаңыз.
# A push of a face refusal; $stage is one of kernel-push-stage-*.
kernel-push-not-built = Бет жылжымады: { $stage }. Кішірек қашықтықты алыңыз.
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-offset = қисық беттің ығысуы денеге тұйықталмады
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-result = бет жылжығаннан кейін дене бос болып қалды
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-tool = беттен оны жылжытатын дене құрылмады
# A hole refusal: the counterbore or countersink is not wider than the hole.
kernel-recess-not-wider = { $recess } цекілеу не зенкерлеу { $hole } тесіктен кең емес, сатылы ойық жоқ. Оны тесіктен кеңірек етіңіз.
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-faces = табылған контурлар бойынша бірде-бір бет құрылмады
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-regions = тор беттерге бөлінбеді
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-sew = беттер денеге тігілмеді
# A removal of faces refusal: the body could not be closed after it.
kernel-remove-faces-not-closed = Беттерді алып тастағаннан кейін дене жабылмады: көрші беттер түйіскенше созылмайды. Элементті толығымен (тесікті түбімен, шығыңқыны үстімен) не азырақ бетті алып тастаңыз.
# A removal of faces refusal: the body has as many faces as before.
kernel-removed-no-face = Бірде-бір бет алынбады: дене бұрынғы бет санымен қайтты. Беттерді қайта таңдаңыз.
# Part of kernel-blend-not-built: which edges.
kernel-scope-every-edge = дененің барлық қырларында
# Part of kernel-blend-not-built: which edges.
kernel-scope-these-edges = таңдалған қырларда
# A loft refusal: one section does not close; $section counts from 1.
kernel-section-not-closed = Барлығы { $of } қиманың ішінде { $section } нөмірлісі тұйық контурға айналмайды. Оның эскизіндегі контурды тұйықтаңыз.
# A fault: the saved geometry of a body cannot be read.
kernel-shape-bytes-unreadable = Дененің сақталған геометриясы оқылмайды. Модельді қайта құрыңыз; қайталанса, жобаны сақтап, ақау туралы хабарлаңыз.
# A shell refusal; $stage is one of kernel-shell-stage-*.
kernel-shell-not-built = Қабық құрылмады: { $stage }{ $cause }. Басқа қабырға қалыңдығын байқап көріңіз не дене қарапайымырақ кезде қабықты тізбекте ертерек жасаңыз.
# A shell refusal: the body is made of several closed shells.
kernel-shell-of-multi-shell-body = { $shells ->
    [one] { $shells } қабықтан тұратын денеге тұтастай қабық жасалмайды. Қабықты ертерек, массивтен, айнадан не екінші қабықтан бұрын жасаңыз.
   *[other] { $shells } қабықтан тұратын денеге тұтастай қабық жасалмайды: ол қазірдің өзінде қуыс не көшірмелерден жиналған. Қабықты ертерек, массивтен, айнадан не екінші қабықтан бұрын жасаңыз.
}
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-halves = ортадағы қабырғаның екі жартысы қосылмады
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-offset = беттер қабырғаға ығыспайды
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-opening = ашылатын бетті қабырға арқылы кесу мүмкін болмады
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-wall = қабырғаны денеден ойып алу мүмкін болмады
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-unsaid = ; ядро себебін айтпады
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-bad-normals = ; беттің бір нүктесінде сыртқа бағыты жоқ: оның беті сол жерде бүгіледі не нүктеге тарылады
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-c0 = ; беттің ішінде сынық бар
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-not-connected = ; ашулардан кейін қалғаны бірге тұрмайды
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-trim-edges = ; ығысқан беттерді түйіскен жерінде кесу мүмкін болмады
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-fuse-vertices = ; ығысқан беттердің бұрыштарын біріктіру мүмкін болмады
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-extend-edge = ; ығысқан бетті көршісіне дейін созу мүмкін болмады
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-mixed = ; бір қыр бойымен екі бет жерінде тегіс, жерінде бұрышпен түйіседі
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-degenerated-face = ; бет теріс айналар еді: қабырға оның ең тығыз иілуінен қалың
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-no-faces = ; қабырғаның бірде-бір беті шықпады
# A shell refusal: the wall is at least as thick as the smallest rounding of the body.
kernel-shell-thickness-over-round = { $thickness } қабырға дененің ең кіші дөңгелектеуінен ({ $round }) жұқа емес: ығысу оны толық жейді, қабық құрылмайды. { $round }-ден жұқа қабырғаны алыңыз не дөңгелектеуді үлкейтіңіз.
# Part of kernel-not-above-zero: which size.
kernel-size-angle = бұрыш
# Part of kernel-not-above-zero: which size.
kernel-size-depth = тереңдік
# Part of kernel-not-above-zero: which size.
kernel-size-diameter = диаметр
# Part of kernel-not-above-zero: which size.
kernel-size-distance = қашықтық
# Part of kernel-not-above-zero: which size.
kernel-size-height = биіктік
# Part of kernel-not-above-zero: which size.
kernel-size-lead = бұранда сызығының жүрісі
# Part of kernel-not-above-zero: which size.
kernel-size-leg = фаска катеті
# Part of kernel-not-above-zero: which size.
kernel-size-length = ұзындық
# Part of kernel-not-above-zero: which size.
kernel-size-radius = радиус
# Part of kernel-not-above-zero: which size.
kernel-size-starts = кіріс саны
# Part of kernel-not-above-zero: which size.
kernel-size-chord = хорда
# Part of kernel-not-above-zero: which size.
kernel-size-surface-radius = бұранда сызығы жүретін беттің радиусы
# Part of kernel-not-above-zero: which size.
kernel-size-thickness = қалыңдық
# A refusal: the body has no solid at the place asked; $solid counts from 1.
kernel-solid-missing = { $solids ->
    [one] Денеде { $solid } нөмірлі бөлік жоқ: онда тек бір бөлік бар. Бар бөлікті таңдаңыз.
   *[other] Денеде { $solid } нөмірлі бөлік жоқ: онда { $solids } бөлік бар. Бар бөлікті таңдаңыз.
}
# A fault: an operation that makes a body from nothing was given a body.
kernel-source-unused = Операцияға ол пайдаланбайтын дене берілді. Жобаны сақтап, ақау туралы хабарлаңыз.
# A split refusal: the body fell into another number of pieces than asked.
kernel-split-piece-count = { $got ->
    [one] Дене { $asked } бөліктің орнына бір бөлік болып қалады. Жазықтықты жылжытыңыз не бөлік санын қайта беріңіз.
   *[other] Дене { $asked } бөліктің орнына { $got } бөлікке бөлінеді. Жазықтықты жылжытыңыз не бөлік санын қайта беріңіз.
}
# A stitch refusal: the sheets do not touch.
kernel-stitch-nothing-joined = Ештеңе тігілмеді: таңдалған парақтардың ортақ қырлары жоқ, олар жанаспайды. Қырма-қыр түйісетін парақтарды таңдаңыз.
# Said when the person stopped the work.
kernel-stopped = Операция тоқтатылды.
# A replacement of faces refusal: the sheet does not close the opening.
kernel-surface-does-not-close = { $free ->
    [one] Бет-қабат ойықты жаппайды: бір қыр жұпсыз қалды. Жамауды ауыстырылатын беттерді шектейтін сол қырлар бойынша құрыңыз.
   *[other] Бет-қабат ойықты жаппайды: { $free } қыр жұпсыз қалды. Жамауды ауыстырылатын беттерді шектейтін сол қырлар бойынша құрыңыз.
}
# A sweep refusal: the profile could not be carried along the path.
kernel-sweep-not-built = Профильді траектория бойымен жүргізу мүмкін болмады. Профильдің траекторияның басында, оған көлденең тұрғанын тексеріңіз.
# A sweep refusal: the profile stopped being a face when carried to the start of the path.
kernel-sweep-profile-lost = Траекторияның басына көшірілгенде профиль бет болудан қалды. Профильді траекторияның басына қойыңыз.
# A thicken refusal: the face cannot be made a plate of this thickness.
kernel-thicken-not-built = Беттен бұл қалыңдықтағы пластина шықпайды. Кішірек қалыңдықты алыңыз.
# A helical feature refusal: more starts than can be built.
kernel-too-many-starts = { $starts ->
    [one] Бір кіріс берілді, ал ең көбі { $limit } құрылады. Кіріс санын азайтыңыз.
   *[other] { $starts } кіріс берілді, ал ең көбі { $limit } құрылады. Кіріс санын азайтыңыз.
}
# A primitive refusal: the tube of a torus is not thinner than its ring.
kernel-torus-through-itself = Түтік сақинадан жұқа емес, сондықтан тор өзін-өзі қиып өтеді. Түтік радиусын сақина радиусынан кіші етіңіз.
# A trim refusal: the tool does not divide the body.
kernel-trim-divides-nothing = Құрал денені бөлмейді: кесіп тастайтын ештеңе жоқ. Құралды денені кесіп өтетіндей етіп жылжытыңыз.
# A trim refusal: no piece lies on the side to keep.
kernel-trim-keeps-nothing = Парақ шертілген жерде оның ешбір бөлігі жоқ. Кесуді қайта ашып, парақтың қалатын бөлігін шертіңіз.
# A fault: the profile came in a layout of another version.
kernel-wire-version = Профиль бұл бағдарлама оқымайтын { $got } нұсқадағы жазбамен келді. Жобаны сақтап, ақау туралы хабарлаңыз.
# An export fault: a body to write is not built.
kernel-write-body-not-held = Экспортталатын дене құрылмаған. Модельді қайта құрып, экспортты қайталаңыз.
# An export fault: the file could not be written.
kernel-write-failed = { $format } файлын жазу мүмкін болмады. Қалтаға жазуға болатынын және дискіде бос орын бар екенін тексеріңіз.
contour-lost-letter = Әріп жоғалды: оның мәтіні көмекшіге ауыстырылды немесе қайта жазылды. Басқа әріпті таңдаңыз.
contour-lost-not-drawn = Контур жоғалды: оның қисығы көмекшіге ауыстырылды. Қисықты геометрияға қайтарыңыз немесе басқа контурды таңдаңыз.
contour-lost-opens = Контур тұйықталмаған және аймақ құрамайды. Оны эскизде тұйықтаңыз немесе басқасын таңдаңыз.
contour-lost-waits = Контур жоғалды: оның қисықтары немесе мәтіні эскизде жойылды. Басқасын таңдаңыз.
copy-insides-in-source = Бұл ішкі жинақтың көшірмесі: оның құрамы бастапқыда өзгертіледі.
datum-here-never-placed = Датум бір рет те салынбаған: оны бекітетін жер жоқ. Оның тірегін қайта көрсетіңіз.
joint-in-a-copy = Бұл ішкі жинақтың көшірмесі: оның қосылыстары мен түйісулері бастапқыда өзгертіледі.
op-datum-where-it-stands = «{ $name }» орнында бекіту
rebuild-seat-aside = Бұл тұрған нәрсе қазір салынбаған — кері қайтару сызығынан тыс, өшірулі немесе қатемен: ол тұрған жерінде тұр және тірек салынғанда оған қайта оралады.
timeline-reorder-out-of-history = Эскиз және көмекші геометрия салу ретінен тыс тұрады: олар қай жерде тұрса да оқылады. Олардың неде тұрғанын өзгерту үшін басқа жазықтықты немесе жақты көрсетіңіз.

cam-nothing-to-import = Өңдеуге енгізу үшін бөлшектің денесін таңдаңыз.
cam-part-already-imported = Бұл дене өңдеуде бар.
cam-part-twice = Бір дене екі рет таңдалды: әр денені бір рет таңдаңыз.
cam-no-such-part = Бұл бөлшек енді өңдеуде жоқ.
cam-copy-no-shape = Дененің нақты пішіні жоқ: бөлшектің қатты денесін таңдаңыз.
cam-part-unchanged = Бөлшек енгізілген күйінде: қайта енгізетін ештеңе жоқ.
cam-section-unreadable = Бұл файлдағы өңдеу деректері оқылмайды. Олар сол күйінде сақталды.
cam-section-unwritable = Өңдеу деректерін жазу мүмкін болмады.
cam-section-newer = Өңдеу деректерін бағдарламаның жаңа нұсқасы жазған (нұсқа { $found }; бұл нұсқа { $reads } дейін оқиды). Олармен жұмыс істеу үшін бағдарламаны жаңартыңыз.
toolpath-not-finite = Тапсырманың бір мәні сан емес. Сан енгізіңіз.
toolpath-feed-not-positive = { $feed } мм/мин беріліспен фреза қозғалмайды. Нөлден үлкен беріліс енгізіңіз.
toolpath-speed-not-positive = { $speed } айн/мин кезінде шпиндель кеспейді. Нөлден үлкен айналым енгізіңіз.
toolpath-diameter-not-positive = Диаметрі { $diameter } фреза ештеңе кеспейді. Нөлден үлкен диаметр енгізіңіз.
toolpath-no-flutes = Тісі жоқ фреза ештеңе кеспейді. Кемінде бір тіс енгізіңіз.
toolpath-flute-length-not-positive = Ұзындығы { $length } кескіш бөлік ештеңе кеспейді. Нөлден үлкен ұзындық енгізіңіз.
toolpath-tool-number-zero = 0 нөмірлі құрал шпиндельді босатады. 1-ден басталатын нөмір енгізіңіз.
toolpath-step-down-not-positive = { $step } төмен қадаммен түбіне жету мүмкін емес. Нөлден үлкен қадам енгізіңіз.
toolpath-lead-out-of-range = { $size } кірме жол жарамайды. Нөлден үлкен, { $most } мәнінен аспайтын кірме жол енгізіңіз.
toolpath-slope-out-of-range = { $slope }° кіру бұрышы жарамайды. { $least }° пен { $most }° аралығындағы бұрышты енгізіңіз.
toolpath-helix-out-of-range = { $radius } спираль радиусы жарамайды. { $least } мен { $most } аралығындағы радиусты енгізіңіз.
toolpath-run-out-out-of-range = Шеттен { $size } шығу жарамайды. Нөл не одан үлкен, { $most } мәнінен аспайтын сан енгізіңіз.
toolpath-dwell-zero = Уақыты жоқ кідіріс ештеңе істемейді. Нөлден үлкен уақыт енгізіңіз.
toolpath-clearance-below-retract = Қауіпсіз биіктік { $clearance } қайтару биіктігінен { $retract } төмен. Қауіпсіз биіктікті көтеріңіз.
toolpath-retract-not-above-top = Қайтару биіктігі { $retract } үстінен { $top } жоғары емес. Қайтару биіктігін көтеріңіз.
toolpath-feed-above-retract = Беріс биіктігі { $feed } қайтару биіктігінен { $retract } жоғары. Беріс биіктігін түсіріңіз.
toolpath-feed-not-above-top = Беріс биіктігі { $feed } үстінен { $top } жоғары емес. Беріс биіктігін көтеріңіз.
toolpath-bottom-not-below-top = Түбі { $bottom } үстінен { $top } төмен емес. Түбін түсіріңіз.
toolpath-too-many-passes = { $depth } тереңдік { $step } қадаммен тым көп өтуді қажет етеді. Үлкенірек қадам енгізіңіз.
toolpath-no-holes = Бұрғылау циклінде бірде-бір тесік жоқ. Кемінде біреуін таңдаңыз.
toolpath-drill-retract-not-above-bottom = Бұрғылаудың қайтару жазықтығы { $retract } түбінен { $bottom } жоғары емес. Қайтару жазықтығын көтеріңіз.
toolpath-drill-start-below-retract = Бұрғылаудың басы { $start } қайтару жазықтығынан { $retract } төмен. Басын көтеріңіз.
toolpath-peck-not-positive = { $peck } шоқумен түбіне жету мүмкін емес. Нөлден үлкен шоқу енгізіңіз.
toolpath-kind-rapid = бос жүріс
toolpath-kind-cut = кесу
toolpath-kind-plunge = тік ену
toolpath-kind-ramp = көлбеу ену
toolpath-kind-lead-in = кірме жол
toolpath-kind-lead-out = шықпа жол
toolpath-kind-retract = көтерілу
toolpath-motion-rapid = жылдам жылжу
toolpath-motion-line = түзу бойымен қозғалыс
toolpath-motion-arc = доға
toolpath-move-not-finite = Жолдың қозғалысы координатасы сан емес нүктеге апарады. Осы қате туралы хабарлаңыз.
toolpath-move-kind-and-motion = «{ $kind }» қозғалысы «{ $motion }» ретінде салынған. Осы қате туралы хабарлаңыз.
toolpath-move-fed-from-nowhere = «{ $kind }» қозғалысы фреза орнына қойылмай тұрып салынған. Осы қате туралы хабарлаңыз.
toolpath-move-compensation-off-straight = Радиус түзетуі түзу емес «{ $kind }» қозғалысында қосылды не өшірілді. Осы қате туралы хабарлаңыз.
toolpath-move-rapid-compensated = Радиус түзетуі қосулы кезде бос жүріс салынды. Осы қате туралы хабарлаңыз.
toolpath-move-compensation-twice = Радиус түзетуі қосулы тұрғанда қайта қосылды. Осы қате туралы хабарлаңыз.
toolpath-move-compensation-not-on = Радиус түзетуі қосылмаған кезде өшірілді. Осы қате туралы хабарлаңыз.
toolpath-move-told-off-span = Тірекке арналған бөлшек сызығы өз түзету бөлігінен тыс салынды. Осы қате туралы хабарлаңыз.
toolpath-move-z-still-twice = Түзету қосулы кезде траектория қатарынан екі рет тек Z бойымен жүреді. Осы қате туралы хабарлаңыз.
toolpath-move-whole-turn = Тұтас шеңбер бір қозғалыспен салынған. Осы қате туралы хабарлаңыз.
toolpath-move-arc-off-circle = Жолдың доғасы өз центрінен { $start } қашықтықта басталып, { $end } қашықтықта аяқталады. Осы қате туралы хабарлаңыз.
toolpath-program-no-tool = Бағдарлама құрал қойылмай тұрып кеседі. Алдымен құрал ауыстыруды қосыңыз.
toolpath-program-spindle-off = Бағдарлама шпиндель тоқтап тұрғанда кеседі. Алдымен шпиндельді қосыңыз.
toolpath-profile-no-chains = Фрезаны жүргізетін контур жоқ. Контурды таңдаңыз.
toolpath-profile-side-of-open-chain = { $chain } контуры тұйықталмаған: оның сыртқы да, ішкі де жағы жоқ. «Сол жақта», «оң жақта» немесе «контур бойымен» таңдаңыз.
toolpath-profile-tool-too-big = { $diameter } фреза { $chain } контурынан ештеңе қалдырмайды. Кішірек фреза алыңыз немесе әдіпті азайтыңыз.
toolpath-profile-stock-on-centreline = Контурдың дәл бойымен жүргенде әдіп болмайды; { $stock } жарамайды. Әдіпті 0 етіңіз немесе контурдың бүйірінен кесіңіз.
toolpath-profile-lead-on-centreline = Контурдың дәл бойымен жүргенде кірме жолдың жағы жоқ. Кірме жолды алып тастаңыз немесе контурдың бүйірінен кесіңіз.
toolpath-profile-piece-not-laid = { $chain } контурын айналатын жол салынбады. Осы қате туралы хабарлаңыз.
toolpath-profile-lead-hits-part = { $chain } контурының кірме не шықпа жолы бөлшекке кіріп кетеді. Оны қысқартыңыз не басқа кіру нүктесін таңдаңыз.
toolpath-profile-helix-on-centreline = Контурдың өзімен жүргенде спиральға орын жоқ. Көлбеу кіруді таңдаңыз не контурдың жанынан кесіңіз.
toolpath-profile-helix-hits-part = { $chain } контурының жанындағы радиусы { $radius } спираль бөлшекке кіріп кетеді. Кішірек радиус енгізіңіз, көлбеу кіруді не басқа кіру нүктесін таңдаңыз.
toolpath-block-no-box = Дайындаманың өлшемі жоқ. Баптаудың бөлшектерін тексеріңіз.
toolpath-block-no-cell = Дайындаманы симуляцияға дайындау мүмкін болмады. Оның өлшемін тексеріңіз.
cam-setup-no-parts = Баптауға кемінде бір бөлшек керек: өңдейтін бөлшектерді таңдаңыз.
cam-setup-part-twice = Бөлшек баптауда екі рет аталған.
cam-no-such-setup = Бұл баптау өңдеуде енді жоқ.
cam-setup-unchanged = Баптау сұралғандай: өзгертетін ештеңе жоқ.
cam-order-unchanged = Баптау операциялары фрезалар бойынша тұр.
cam-kit-empty = Станоктың немесе оның тірегінің көшірмесі бос. Станокты қайта таңдаңыз.
cam-kit-unchanged = Жоба осы станок пен осы тірекке жазылып жатыр.
cam-setup-place-out-of-range = Үстелдегі орын оның ортасынан 10 м-ден алыс болмауы керек.
cam-kit-not-held = Бұл баптау жобаның станогын алады, өзінікі жоқ. Станок «Станокты таңдау» командасымен ауыстырылады.
cam-no-chain = Контур ешбір тізбек бойымен жүрмейді: бөлшектің қырын немесе бетін таңдаңыз.
cam-no-rows-named = Жұмыс жоспарының жолдарын таңдаңыз.
cam-chains-at-levels = Тізбектер баптаудың екі биіктігінде жатыр: бір операция бір биіктіктегі тізбектерді кеседі. Әр биіктікке операция жасаңыз.
cam-part-in-setup = Бөлшек баптауда өңделеді: алдымен баптауды алып тастаңыз.
cam-setup-part-cut = Баптаудың операциясы осы бөлшекті кеседі немесе Z нөлін содан алады: алдымен операцияны алып тастаңыз немесе бөлшекті баптауда қалдырыңыз.
cam-setup-margin-out-of-range = Дайындаманың әдібі 0-ден 1000 мм-ге дейін болуы керек.
cam-setup-box-under-parts = Дайындаманың білеушесі бөлшектерден кіші. Оны үлкейтіңіз немесе «Бөлшектердің айналасында» таңдаңыз.
cam-setup-bar-under-parts = Шыбық бөлшектерден жіңішке немесе үстіңгі әдіппен қоса олардан қысқа. Үлкенірек өлшем енгізіңіз немесе өрістерді тазалаңыз.
cam-setup-body-under-parts = Дайындама ретінде алынған дене бөлшектерді қамтымайды: олардың бір бөлігі ауада қалар еді. Бөлшектерді қоршаған денені немесе дайындаманың басқа түрін алыңыз.
cam-setup-stock-is-part = Дайындаманың денесі — өңделетін бөлшектердің бірі. Басқа денені таңдаңыз.
cam-setup-rest-not-before = Қалдық тек жоспарда осы баптаудан бұрын тұрған баптаудан алынады.
cam-setup-zero-off-parts = Нөл осы баптауда жоқ бөлшекте тұр. Нөлді қайта таңдаңыз.
cam-setup-face-off-parts = Жақ осы баптауда жоқ бөлшекке тиесілі. Баптау бөлшегінің жағын таңдаңыз.
cam-sheet-thickness-out-of-range = Табақтың қалыңдығы 0,01-ден 1000 мм-ге дейін болуы керек.
cam-sheet-no-outline = Эскизден табақ кесілмейді: онда тұйық контур жоқ.
cam-sheet-gone = Бұл табақтың эскизі CAD-та жойылған.
cam-setup-no-such-offset = Нөлдің ығысуы G54 немесе одан әрі болуы керек.
cam-no-such-operation = Бұл жол жұмыс жоспарында енді жоқ.
cam-sim-stopped = Өңдеу есебі тоқтатылды: жаңасы есептелуде.
cam-operation-unchanged = Өзгертетін ештеңе жоқ: жұмыс жоспарында солай тұр.
cam-operation-kind-changed = Операция басқа түрде: оны өз құралымен өзгертіңіз.
cam-curves-cross = Контурлар қиылысады. Оларды бір-бірлеп таңдаңыз.
cam-no-such-tool = Операция құралдар кестесінде жоқ құралды атайды: оған құрал таңдаңыз.
cam-tool-not-fit = Құрал операция сұрағанды кеспейді: контур мен ойық үшін шеткі фреза, қалта, алаңдар мен беттеу үшін ұшы жалпақ фреза, гравировка үшін кез келген фреза, бұрғылау үшін бұрғы таңдаңыз.
cam-tool-in-use = Бұл құралмен операция кеседі: алдымен оған басқа құрал таңдаңыз.
cam-tool-unchanged = Құрал қазір де осындай: өлшемін өзгертіңіз не басқа фреза таңдаңыз.
cam-tool-number-held = T{ $number } нөмірі кестенің басқа фрезасында: бұған бос нөмір беріңіз.
cam-tool-twice = Кестеде дәл осындай нөмірлі осындай құрал бар: операцияларға соны таңдаңыз.
cam-nothing-to-add = Қосатын ештеңе жоқ: бірде-бір операция берілмеген.
cam-curves-broken = Қисықтар бір-біріне жалғаспайды: бір тізбектің қисығын таңдаңыз.
sketch-runs-nothing = Эскиздің қисықтарын, мәтінін немесе контурын таңдаңыз.
sketch-runs-two-sketches = Қисықтар екі эскизде жатыр: бір эскиздің қисықтарын таңдаңыз.
sketch-runs-unseated = Эскиз әлі орналастырылмаған: қайта құруды күтіңіз.
sketch-runs-construction = Көмекші қисық фрезерленбейді: геометрия қисығын таңдаңыз.
sketch-runs-broken = Қисықтар бір-біріне жалғаспайды: бір тізбектің қисығын таңдаңыз.
sketch-runs-not-a-spot = Тесік нүктеге немесе тұтас шеңберге қойылады: нүктелерді, шеңберлерді немесе эскизді таңдаңыз.
cam-holes-two-diameters = Тесіктер екі диаметрлі: бір бұрғы — бір диаметр, бір диаметрлі тесіктерді таңдаңыз.
cam-drill-wider-than-hole = { $drill } бұрғысы { $hole } тесігінен кең: ол бөлшекті бүлдіреді.
cam-tap-not-of-hole = { $tap } метчигі { $hole } тесікке кірмейді: ол басқа бұрандаға бұрғыланған. Осы тесікке метчик таңдаңыз не алдымен осы метчикке тесік бұрғылаңыз.
cam-holes-not-of-copy = Тесіктер өңдеуде жоқ бөлшек көшірмесінен алынған: оларды қайта таңдаңыз.
cam-hole-not-along-z = Тесік баптаудың Z осі бойымен жүрмейді: оны тік тұратын баптауда бұрғылаңыз.
cam-part-not-in-setup = Операция өз баптауында жоқ бөлшекті кеседі: бөлшекті баптауға қосыңыз.
cam-chain-not-of-copy = Контур өңдеуде енді жоқ бөлшек көшірмесінен алынған: контурды қайта таңдаңыз.
cam-chain-not-closed = Контур тұйықталмаған: айнала жүретін қырларды таңдаңыз.
cam-chamfer-past-outline = Конус ұшы жиектерден { $off } қашықтықта тұр және бұл контурдың ішіне сыймайды. Фаскадан төмен ұшты азырақ енгізіңіз немесе ұшындағы алаңы кішірек конусты таңдаңыз.
cam-chain-not-level = Контур баптауда көлденең жатпайды: үстелге параллель контурды таңдаңыз.
cam-no-more-ids = Өңдеуде ол санай алатын бөлшектердің бәрі бар: қажетсіз бөлшектерді алып тастаңыз.
cam-pick-not-a-part-body = Бөлшектің денесін таңдаңыз.
cam-body-not-built = Бөлшектің денесі әлі құрылмаған: бөлшектің қайта құрылуын күтіп, қайталаңыз.
cam-part-not-brought-in = Бұл бөлшек өңдеуде жоқ.
cam-step-machine = Станокты таңдау
cam-step-import = Бөлшектерді өңдеуге енгізу
cam-step-reimport = Бөлшекті қайта енгізу
cam-step-remove = Бөлшекті өңдеуден алып тастау
# The step that lays a part again.
cam-step-lay-part = Бөлшекті орналастыру
# A refusal.
cam-part-not-laid = Бөлшектің жылжуы не бұрылуы сан емес. Сан енгізіңіз.
cam-step-setup-add = Баптау жасау
cam-step-setup-change = Баптауды өзгерту
cam-step-setup-remove = Баптауды алып тастау
cam-no-setup-picked = Баптауды таңдаңыз.
cam-no-controller = Таңдалған тірек кіріктірілгендердің де, сіздің тірек файлдарыңыздың да арасында жоқ: «Станокты таңдау» басып, басқасын таңдаңыз.
cam-machine-gone = Таңдалған станок кіріктірілгендердің де, сіздің станок файлдарыңыздың да арасында жоқ, жобада оның көшірмесі де жоқ: «Станокты таңдау» басып, басқасын таңдаңыз.
cam-machine-controller-gone = Станок атайтын тірек кіріктірілгендердің де, сіздің тірек файлдарыңыздың да арасында жоқ: оның файлын қайтарыңыз немесе станокты түзетіңіз.
cam-kit-unread = Жобамен сақталған станок көшірмесі оқылмайды: «Станокты таңдау» басып, станокты қайта таңдаңыз.
cam-gcode-file = G-код бағдарламасы
cam-no-operation-picked = Жұмыс жоспарының жолын таңдаңыз.
cam-write-no-operation = Бағдарламасын жазу үшін жұмыс жоспарының операциясын таңдаңыз.
cam-setup-not-written = { $operation }: { $why } Баптаудың бірде-бір бағдарламасы жазылмады.
cam-setup-no-operations = Баптауда жазатын операция жоқ. Алдымен операция қосыңыз.
cam-nothing-worked = Баптаудың барлық операциялары уақытша өшірілген: алдымен біреуін қосыңыз.
cam-write-left-out = Операция уақытша өшірілген: бағдарламасын жазу үшін алдымен оны қосыңыз.
cam-no-row-picked = Алдымен «Жұмыс жоспарында» бір баптауды немесе бір операцияны таңдаңыз.
cam-no-tool-picked = Кестенің құралын таңдаңыз.
cam-move-no-place = Жолды басқа жолдан жоғары не төмен немесе баптау жолына жіберіңіз.
cam-step-contour-change = Контурды өзгерту
cam-step-operation-remove = Жұмыс жоспарынан алып тастау
cam-step-operation-move = Жұмыс ретін өзгерту
cam-step-setup-move = Баптаулар ретін өзгерту
cam-pick-not-a-copy = Үстелдегі бөлшекті таңдаңыз: таңдалғаны өңдеуге енгізілген бөлшек емес.
cam-setup-margin-not-number = Әдіпті санмен енгізіңіз.
cam-setup-material-gone = Таңдалған материал енді ешбір кітапханада жоқ. Басқасын таңдаңыз немесе кітапханасын қайтарыңыз.
cam-step-contour = Контур қосу
cam-step-pocket = Қалта қосу
cam-step-pocket-change = Қалтаны өзгерту
cam-step-slot = Ойық қосу
cam-step-slot-change = Ойықты өзгерту
cam-step-face = Бетін тегістеуді қосу
cam-step-face-change = Бетін тегістеуді өзгерту
cam-step-flats = Алаңдарды қосу
cam-step-flats-change = Алаңдарды өзгерту
cam-holes-not-a-hole = Таңдалғаны баптаудың үстінен бұрғыланатын тесік емес: тесіктің қабырғасын немесе жиегін таңдаңыз.
cam-holes-free-form = Бөлшектің пішіні еркін, одан дөңгелек тесіктер табылмайды. Тесіктердің орталықтарын эскиз нүктелерімен қойып, соларды таңдаңыз.
cam-thread-not-a-rod = Бұл құрал бойымен тұрған дөңгелек сырық емес. Сырықтың қабырғасын немесе жиегін не тесіктегі бұранданы таңдаңыз.
cam-step-drill = Бұрғылау қосу
cam-step-drill-change = Бұрғылауды өзгерту
cam-find-holes-none = Бөлшекте бұл баптауда үстінен бұрғыланатын тесік жоқ.
cam-step-find-holes = Тесіктерді табу
cam-step-tool-remove = Құралды кестеден алып тастау
cam-step-tool-update = Құралды кітапханадан жаңарту
cam-step-tool-number = Құралға нөмір беру
cam-step-engrave = Гравюра қосу
cam-step-engrave-change = Гравюраны өзгерту
cam-step-v-carve = V-гравюра қосу
cam-step-v-carve-change = V-гравюраны өзгерту
cam-step-rough-3d = 3D қаралай өңдеу
cam-step-rough-3d-change = 3D қаралай өңдеуді өзгерту
cam-step-waterline = Деңгейлі айналым
cam-step-waterline-change = Деңгейлі айналымды өзгерту
cam-step-parallel = Бет бойымен жолдар
cam-step-parallel-change = Бет жолдарын өзгерту
cam-step-project = Бетке гравюра
cam-step-project-change = Беттегі гравюраны өзгерту
cam-step-pencil = Бұрыштарды өту
cam-step-pencil-change = Бұрыштарды өтуді өзгерту
cam-surface-no-part = Бөлшек таңдалмаған немесе екі рет таңдалған: бөлшектерді таңдаңыз
cam-surface-not-meshed = Бөлшек беті оқылмайды: бөлшекті қайта енгізіңіз
cam-surface-too-many = Бөлшек көшірмелері бірге { $most } үшбұрыштан асады, мұнша көпті бірден есептеуге болмайды. Көшірме санын азайтыңыз немесе оларды бірнеше операцияға бөліңіз
cam-surface-coarse = Бөлшек бетінен { $strays } ауытқумен оқылған, бұл { $tolerance } дәлдігінен дөрекі: { $least } немесе одан үлкен дәлдік енгізіңіз
cam-step-chamfer = Фаска қосу
cam-step-chamfer-change = Фасканы өзгерту
cam-step-manual = Қол қадамын қосу
cam-step-manual-change = Қол қадамын өзгерту
cam-manual-no-setup = Алдымен бөлшекті баптаңыз: қол қадамы баптауда тұрады.
cam-manual-blank = Не істеу керегін жазыңыз: қол қадамында сөз жоқ.
cam-op-setup-gone = Таңдалған баптау енді жоқ: жолақтан басқасын таңдаңыз.
cam-op-setup-not-of-part = Таңдалған баптауда бұл бөлшек жоқ: жолақтан ол бар баптауды таңдаңыз.
cam-lack-part = Алдымен бөлшекті енгізіңіз: «Бөлшекті енгізу» батырмасын басыңыз.
cam-step-setup-activate = Баптауды белсенді ету
cam-step-order-by-tools = Операцияларды фрезалар бойынша реттеу
cam-step-rows-carry = Басқа баптауға ауыстыру
cam-step-rename = Жұмыс жоспарында атын өзгерту
cam-step-leave-out = Жұмыс жоспарында уақытша өшіру
cam-step-work = Жұмыс жоспарында қосу
cam-step-operation-copy = Операцияны көшірмелеу
cam-step-setup-copy = Баптауды көшірмелеу
cam-op-setup-several = Белсенді баптауда бұл бөлшек жоқ, ал бірнеше басқасында бар: жолақтан баптауды таңдаңыз.
cam-write-old-copy = { $why } Бұрынғы көшірме бойынша жазу үшін «Жұмыс жоспарындағы» жолды тінтуірдің оң жағымен басып, «Бағдарламаны бұрынғы көшірме бойынша жазу» таңдаңыз.
cam-write-clashes = { $operations }: { $why } Бәрібір жазу үшін «Бағдарламалар» терезесінде бағдарлама жанындағы «Соқтығыспен жазу» түймесін басыңыз.
cam-write-clashes-checking = Жолдар әлі соқтығысқа тексерілуде. Сәлден соң қайта басыңыз.
cam-manual-too-long = Қол қадамының сөздері тым ұзын: ең көбі { $most } таңба.
cam-change-by-hand = Фрезаны T{ $number } фрезасына қолмен ауыстырып, Z орнату үшін оны тигізіңіз
cam-touch-on-faced = Осы фрезамен тегістелген бетке тиіп, сол жерге Z нөлін қойыңыз
cam-touch-face-not-of-copy = Бөлшек өзгерді, ал Z нөлінің жағы оның бұрынғы көшірмесінен: операцияны ашып, жақты қайта шертіңіз
cam-touch-face-not-up = Бұл жаққа фрезамен тию мүмкін емес: шпиндельге қараған жазық жақты шертіңіз
cam-touch-face-covered = Z нөлінің жағы әлі металл астында: жоғарыдағы бірде-бір операция оған жетпейді. Бұл операцияны жақты ашатын операциядан төмен жылжытыңыз немесе басқа нөл таңдаңыз
cam-touch-face-cut-away = Z нөлінің жағын осы операцияға дейін бетін тегістеу кесіп тастаған: басқа нөл таңдаңыз
cam-touch-on-face = Осы фрезамен баптау нөлінен Z { $level } биіктіктегі жаққа тиіп, сол жерге Z нөлін қойыңыз
cam-touch-set-back = Z нөлі қайтадан баптаудағыдай: оны сол жерге қайта қойыңыз
cam-touch-set-back-faced = Z нөлі қайтадан баптаудағыдай: осы фрезамен тегістелген бетке тиіп, сол жерге Z { $level } қойыңыз
cam-sheet-touch-on-face = { $number }-операция: фрезамен баптау нөлінен Z { $level } биіктіктегі жаққа тиіп, сол жерге Z нөлін қойыңыз
cam-sheet-touch-set-back = { $number }-операция: Z нөлі қайтадан баптаудағыдай, оны сол жерге қайта қойыңыз
cam-sheet-touch-set-back-faced = { $number }-операция: Z нөлі қайтадан баптаудағыдай, фрезамен тегістелген бетке тиіп, сол жерге Z { $level } қойыңыз
cam-before-this = Осының алдында: { $words }
cam-after-this = Осыдан кейін: { $words }
cam-sketch-not-of-part = Эскиз енгізілген бөлшекте емес: алдымен оның бөлшегін өңдеуге енгізіңіз.
cam-cut-no-setup = Бөлшектің баптауы жоқ: алдымен оны баптаңыз.
cam-cut-parts-of-no-setup = Таңдалған бөлшектер бір баптауға кірмейді: бір баптаудың бөлшектерін таңдаңыз немесе бәрінен баптау жасаңыз.
cam-cut-not-number = Тереңдікті, фрезаны және қадамды санмен енгізіңіз.
cam-cut-into-part = Фреза бөлшекке { $into } кіреді. Оның бетінде тоқтау үшін тереңдікті { $depth } етіп қойыңыз.
cam-cut-into-bare-part = Фреза бөлшекке { $into } кіреді, ал оның үстінде алынатын дайындама жоқ. Бөлшекті кесіп алу үшін сыртынан «Контурды фрезерлеу» алыңыз; онда қалта жасау үшін оның қырларын таңдаңыз.
cam-cut-leaves-foot = Фреза ұшы дөңгелектелген: қабырғаның астында биіктігі { $high } табан қалады. Қабырға тік шығуы үшін «Түбінен төмен» өрісіне { $below } қойыңыз.
cam-piece-let-go = { $cut } бұл жерді бұрын дәнекерсіз өтпелі кесіп тастайды: мұнда бөлшекті енді ештеңе ұстамайды. Бұл операцияны жоспарда жоғарырақ қойыңыз немесе, егер ол контур болса, онда дәнекерлер қалдырыңыз.
cam-pocket-leaves-foot = Фреза ұшы дөңгелектелген: қабырғаның астында биіктігі { $high } табан қалады. Қабырға тік шығуы үшін тереңдікті { $depth } етіп қойыңыз.
cam-pocket-own-bottoms = Әр бөлшек өз түбіне дейін алынады, біріншісінің тереңдігі көрсетілген. Барлығын бір деңгейге дейін алу үшін тереңдікті жазыңыз.
cam-pocket-levelled = Қазір әр бөлшек өз тереңдігіне алынған. Enter басылса, барлығы өрістегі бір тереңдікке алынады.
cam-chain-pick-copy = Үстелдегі бөлшектің қырын немесе қабырғаларын, не оның эскизінің контурын таңдаңыз.
cam-chain-two-copies = Беттер мен қырлар екі бөлшектен алынған: оларды біреуінен таңдаңыз.
cam-chain-one-face = Бір көлденең бетті не қырлар мен қабырғаларды таңдаңыз: контур солардың бірімен жүреді.
cam-flats-not-up = Шпиндельге ашық көлденең қырларды таңдаңыз: бұл көлбеу, тік немесе төмен қарайды.
cam-flats-covered = Таңдалған қырдың үстінде бөлшек салбырап тұр: фреза оған жоғарыдан жете алмайды.
cam-flats-none = Бұл баптауда бөлшектің үстінен ашық көлденең алаңы жоқ. Бөлшекті аударыңыз немесе басқа операция таңдаңыз.
cam-flats-free-form = Бөлшектің пішіні еркін, жазық алаңдары жоқ. Оны «3D қаралай өңдеу», «Деңгейлермен айналу» не «Жолдармен өңдеу» командасымен өңдеңіз немесе қажетті орынды эскизбен сызып, «Қалтаны фрезерлеу» командасын алыңыз.
cam-flats-open = Бөлшек денесі алаң деңгейінде тұйықталмаған, айналасында не тұрғаны белгісіз. Денені CAD-та түзетіп, бөлшекті қайта енгізіңіз.
cam-flats-unreached = Бұл фрезаға немесе оның спираліне тар, толық не ішінара кесілмей қалатын алаңдар: { $count }. Оларға жіңішкерек фреза немесе басқа кіру жолын алыңыз.
cam-path-rooms-uncut = Фреза өтпейтін, кесілмей қалатын орындар: { $count }. Жіңішкерек фреза алыңыз немесе оларды басқа операциямен кесіңіз.
cam-path-drawing-off-part = Суреттің ұзындығы { $length } бөлігі бөлшектен тыс жатыр және кесілмейді.
cam-rest-after-uncut = Осы баптауда жоғарыдағы операциялардың бірінің жолы жоқ, сондықтан оның не қалдыратыны белгісіз. Сол операцияны түзетіңіз не жұмыстан шығарыңыз.
cam-rest-coarse = Дайындама { $cell } ұяшықтармен есептеледі: бұл фрезаға қалғанын олармен табу мүмкін емес. Кемінде { $least } фрезаны алыңыз не барлығын кесіңіз.
cam-flats-no-face = Кесілетін көлденең қырларды таңдаңыз: қазір бөлшек тұтас таңдалған.
cam-flats-left-covered = Үстінде бөлшек салбырап тұрған, өткізілген көлденең қырлар: { $count }.
cam-flats-hangs = Алаңның жанында бөлшек салбырап тұр, фреза сол жерде оған кіреді. «Тек таңдалғандар» белгісін қойып, басқа алаңдарды алыңыз немесе бөлшекті басқа баптауда аударыңыз.
cam-flats-neighbour = Алаңның жанында баптаудың басқа бөлшегі тұр, фреза шеттен асып оған кіреді. Жіңішкерек фреза алыңыз немесе бөлшектерді алшақтатыңыз.
cam-aside-neighbour = Дайындамада баптаудың басқа бөлшегі тұр, шетіне дейінгі өтулер оған кіреді. «Бүйірлік өтулер» ішінен «Біреу» таңдаңыз.
cam-curves-open = Контур тұйықталмаған. Оны эскизде тұйықтаңыз немесе бойымен ойық фрезерлеңіз.
cam-curves-mixed = Бір операция үшін не эскизді, не бөлшектің өзін алыңыз.
cam-copy-drawing = Бөлшек әлі салынуда: сәл күтіңіз.
cam-copy-undrawn = Бөлшекті салу мүмкін болмады: оны қайта әкеліңіз.
cam-chain-face-not-flat = Бет жазық емес: жазық бетті не оның айналасындағы қырларды таңдаңыз.
cam-chain-free-form = Бөлшектің пішіні еркін, таңдалған бетте өз контуры бар жазық орын жоқ. Қажетті орынды эскизбен сызыңыз немесе бөлшекті «3D қаралай өңдеу», «Деңгейлермен айналу» не «Жолдармен өңдеу» командасымен өңдеңіз.
toolpath-deeper-than-flutes = { $depth } тереңдігі кескіш бөліктен ({ $length }) асады. Ұзынырақ құралды не таязырақ түбін таңдаңыз.
toolpath-tool-number-past-most = Құрал нөмірі { $most } санынан аспайды. Кішірек нөмір енгізіңіз.
toolpath-tip-angle-out-of-range = { $angle }° ұшталу бұрышы бұрғыда болмайды. 0°-тан үлкен және 180°-тан кіші бұрыш енгізіңіз.
toolpath-not-end-mill = Бұл операция шеткі фрезамен кеседі — жалпақ, сфералық немесе радиусты: оған сондай фреза таңдаңыз.
toolpath-not-twist-drill = Бұрғылау бұрғымен жүреді: оған бұрғы таңдаңыз.
toolpath-not-cone = V-гравюра мен фаска конуспен кеседі — V-фрезамен не фаска фрезасымен: оған сондай фреза таңдаңыз.
toolpath-not-hole-cutter = Бұрғылау құралды ось бойымен береді — бұрғы, орталау бұрғысы, зенкер, метчик, развертка не цековка: оған сондай құрал таңдаңыз.
toolpath-not-thread-mill = Бұрандаты бұранда фрезасы фрезерлейді: оған бұранда фрезасын таңдаңыз.
toolpath-cycle-not-of-cutter = Бұл цикл құралға келмейді: метчик бұранда кесу циклімен жүреді, развертка беріліспен шығады, орталау бір жүріспен. Циклды құрал бойынша таңдаңыз.
toolpath-pitch-out-of-range = { $pitch } қадамы диаметрі { $diameter } құралға келмейді. Нөлден үлкен, диаметрден кіші қадам енгізіңіз.
toolpath-no-rows = Көп жіпті бұранда фрезасында кемінде бір қатар тіс бар. Қатарлар санын енгізіңіз.
toolpath-across-out-of-cone = Диаметрі { $diameter } конус ауызда { $across } ені болып тұрмайды. Ұшының алаңынан үлкен, диаметрден аспайтын ен енгізіңіз не кеңірек құрал таңдаңыз.
toolpath-pitch-not-of-cutter = Бұл бұранда фрезасының тістері { $cutter } сайын тұр және { $thread } қадамды бұранданы кеспейді. Бір жіпті бұранда фрезасын не осы қадамдағысын таңдаңыз.
toolpath-chamfer-not-positive = Ені { $width } фаска ештеңе кеспейді. Нөлден үлкен ен енгізіңіз.
toolpath-tip-offset-below-zero = Ұшы фаскадан { $offset } жоғары тұра алмайды. Нөл не одан көп енгізіңіз.
toolpath-corner-past-radius = { $corner } дөңгелектеу { $radius } радиусты фрезаға сыймайды. 0-ден үлкен және радиустан аспайтын дөңгелектеу енгізіңіз.
toolpath-included-angle-out-of-range = Жақтар арасындағы { $angle }° бұрыш конус фрезада болмайды. 0°-тан үлкен және 180°-тан кіші бұрыш енгізіңіз.
toolpath-face-lead-out-of-range = Жоспардағы { $angle }° бұрыш торец фрезада болмайды. 10°-тан 90°-қа дейінгі бұрыш енгізіңіз.
toolpath-tip-past-diameter = Ұштағы { $tip } алаң { $diameter } диаметрлі фрезаға сыймайды. 0-ден диаметрден кішіге дейін алаң енгізіңіз.
toolpath-no-cutting-data = Материалда фреза материалының осы түрі үшін режимдер жоқ: { $class }. Басқа материалды таңдаңыз немесе айналым мен беріуді енгізіңіз.
toolpath-no-spindle-max = Материал шпиндельдің ең жоғары айналымының үлесін сұрайды, ал станок оны атамайды. Станокты таңдаңыз немесе айналымды енгізіңіз.
toolpath-rates-not-positive = Тереңдік, кесу ені немесе материал сандары нөлден үлкен айналым мен беріуді бермейді. Оларды тексеріңіз.
toolpath-tap-past-feed = Қадамы { $pitch } метчик бір айналымда бір қадам төмен түседі: шпиндельдің ең төмен айналымында оған станок төмен беретін { $feed } мм/мин берілістен көп беріліс қажет, бұранда үзіледі. Бұранданы бұрандалық фрезамен кесіңіз немесе айналымы төменірек станокты таңдаңыз.
toolpath-material-no-cutting = Материалда режимдер жоқ: кем дегенде бір фреза класына режим беріңіз.
toolpath-material-table = «{ $class }» класына тіске берілу кестесі оқылмайды: жолдарды өсетін диаметр бойынша, төменгі шекті жоғарғыдан аспайтын, барлық сандарды 0-ден үлкен беріңіз.
toolpath-material-spindle = «{ $class }» класының айналымы 0-ден аспайтын санмен немесе 1-ден асатын үлеспен берілген: жылдамдықты, 0-ден үлкен айналымды немесе 1-ге дейінгі үлесті енгізіңіз.
toolpath-material-plunge = «{ $class }» класының кірісуі берілудің үлесі емес: 0-ден үлкен және 1-ге дейінгі үлесті енгізіңіз.
toolpath-material-twice = Материалда бір фреза материалының «{ $class }» класына екі режим бар: біреуін қалдырыңыз.
toolpath-material-no-source = «{ $class }» класының режимдері дереккөзін атамайды: сандардың қайдан алынғанын көрсетіңіз.
toolpath-class-end-mill = шеткі фрезалар
toolpath-class-cone = конус фрезалар
toolpath-class-drill = бұрғылар
toolpath-class-tap = метчиктер
toolpath-class-reamer = разверткалар
toolpath-class-thread-mill = бұранда фрезалары
toolpath-stepover-not-positive = { $stepover } бүйір қадамы ештеңе алмайды. Нөлден үлкен қадам енгізіңіз.
toolpath-stepover-past-ring = { $stepover } бүйір қадамы сақиналар арасында қырлар қалдырады: бұл фреза үшін ол { $most }, ұшының жалпақ бөлігінің жартысынан аспайды.
toolpath-stepover-past-row = { $stepover } бүйір қадамы жолдар арасында жолақтар қалдырады: бұл фреза үшін ол { $most }, ұшының жалпақ бөлігінен аспайды.
toolpath-stock-past-tool = { $stock } әдібі фреза ортасын қабырғадан шығарады (радиус { $radius }). Минус радиустан үлкен әдіп енгізіңіз.
toolpath-pocket-tool-too-big = { $diameter } фреза қалтаға еш жерде сыймайды. Кішірек фрезаны алыңыз не әдіпті азайтыңыз.
toolpath-pocket-helix-too-wide = Радиусы { $radius } спираль қалтаға сыймайды. Кішірек радиус енгізіңіз не көлбеу кіруді таңдаңыз.
toolpath-pocket-lead-hits-wall = Кірме жол не шықпа жол қалта қабырғаларының жанына сыймайды. Кішірек өлшем енгізіңіз не «Жоқ» таңдаңыз.
toolpath-pocket-compensation-needs-lead = Радиус түзетуі кірісте қосылып, шығыста өшеді. Түзу не доға кіріс пен шығысты таңдаңыз.
toolpath-pocket-compensation-with-relief = Радиус түзетуімен ішкі бұрыштарды кесіп тастауға болмайды. Дөңгеленген бұрыштарды не CAM-дағы түзетуді таңдаңыз.
toolpath-pocket-compensation-gouges = Тірек қалта қабырғаларын { $diameter } фреза радиусына жылжыта алмайды: ішкі доға не бұрыш фрезадан тар. Кішірек фреза не CAM-дағы түзетуді алыңыз.
toolpath-pocket-no-room-to-enter = Қалтада фреза радиусы { $radius } шеңбер бойымен түсетін орын жоқ. Сақиналармен ойып алуды таңдаңыз.
toolpath-pocket-no-regions = Тазалайтын ештеңе жоқ. Тұйық контурды таңдаңыз.
toolpath-pocket-too-many-rings = Қалтаға { $most } сақинадан көп керек болады. Үлкенірек бүйір қадамын енгізіңіз.
toolpath-pocket-too-many-steps = Бейімделгіш ойып алуға { $most } қадамнан көп керек болады. Үлкенірек оңтайлы жүктемені енгізіңіз.
toolpath-pocket-piece-not-laid = Қалта жолы салынбады. Бұл қате туралы хабарлаңыз.
toolpath-rest-nothing-left = Жоғарыдағы операциялар мұнда ештеңе қалдырмаған. Кішірек фрезаны алыңыз, тереңірек енгізіңіз не барлығын кесіңіз.
toolpath-rest-not-reached = { $diameter } фреза мұнда қалғанына жетпейді. Жіңішкерек фрезаны алыңыз.
toolpath-rest-no-finish = Таза өту бүкіл қабырғаны айналады, ал мұнда тек қалғаны кесіледі. Таза өтуді өшіріңіз не барлығын кесіңіз.
toolpath-rest-no-leads = Кірме және шықпа жолдар тұтас сақиналарға салынады, ал мұнда тек қалғаны кесіледі. Екеуіне де «Жоқ» таңдаңыз не барлығын кесіңіз.
toolpath-rest-no-compensation = Радиусқа түзету тұтас қабырғалардың бойымен жүреді, ал мұнда тек қалғаны кесіледі. «CAM-да» түзетуін таңдаңыз не барлығын кесіңіз.
toolpath-rest-no-relief = Бұрыштарды босату бүкіл қабырғаны айналады, ал мұнда тек қалғаны кесіледі. Босатуды өшіріңіз не барлығын кесіңіз.
toolpath-carve-no-regions = Оятын ештеңе жоқ. Тұйық контурды, аймақты немесе мәтінді таңдаңыз.
toolpath-carve-too-many-places = Контурларды { $most } жерден көп айналып өту керек болар еді. Бұл қате туралы хабарлаңыз.
toolpath-carve-floor-too-wide = Конустан кең түбі { $most } сақинадан көп алар еді. Тереңдікті азайтыңыз немесе түбін қалтамен алып, әріптерді бөлек ойыңыз.
toolpath-bore-no-holes = Жонатын тесік жоқ. Дөңгелек тесіктерді таңдаңыз.
toolpath-bore-tool-not-narrower = { $tool } фреза { $hole } тесікті айналып өтпейді. Жіңішкерек фрезаны таңдаңыз немесе тесікті бұрғылаңыз.
toolpath-bore-core-stands = Тек қабырғамен жону { $hole } тұйық тесіктің түбінде өзек қалдырады. Тесікті толық жоныңыз немесе кеңірек фрезаны таңдаңыз.
toolpath-bore-too-steep = { $radius } радиусты шеңбердегі { $pitch } қадам фреза төмен түсетіннен тік. Кішірек қадам енгізіңіз.
toolpath-bore-too-many-rings = Тесік { $most } сақинадан көп алар еді. Кеңірек фрезаны таңдаңыз.
toolpath-bore-too-many-turns = Жону { $most } орамнан көп алар еді. Үлкенірек қадам енгізіңіз.
toolpath-thread-no-threads = Фрезерлейтін бұранда жоқ. Дөңгелек тесіктерді таңдаңыз.
toolpath-thread-cutter-too-wide = { $cutter } бұранда фрезасы { $hole } тесікті айналып өтпейді. Жіңішкерек бұранда фрезасын таңдаңыз.
toolpath-thread-no-depth = { $major } бұранда { $hole } тесіктен кең емес. Үлкенірек бұранда енгізіңіз немесе кішірек тесік бұрғылаңыз.
toolpath-thread-rod-too-thin = Сырық { $rod } бұранда түбінен { $minor } кең емес. Кішірек бұранда енгізіңіз немесе кеңірек сырық таңдаңыз.
toolpath-thread-tip-fills-hole = Бұранда фрезасының ұшы тістерінен { $tip } төмен, ал тесік тереңдігі { $depth }. Тістері ұшына жақынырақ бұранда фрезасын таңдаңыз.
toolpath-thread-passes-out-of-range = { $passes } өту саны рұқсаттан тыс. 1-ден { $most }-ге дейін енгізіңіз.
toolpath-thread-too-many-turns = Бұранда { $most } орамнан көп алар еді. Ірірек қадам немесе қысқарақ бұранда енгізіңіз.
toolpath-face-too-many-rows = Бетін тегістеуге { $most } жолдан көп керек болады. Үлкенірек бүйір қадамын енгізіңіз.
toolpath-finish-not-positive = Таза өтуге алынатын қабаттың қалыңдығы 0-ден үлкен болуы керек. Берілгені { $stock }.
toolpath-finish-past-ring = Таза өтуге { $stock } әдіп түбінде қабырға бойымен қыр қалдырады: бұл фреза үшін ол { $most }, ұшының жалпақ бөлігінің жартысынан аспайды.
toolpath-slot-narrower-than-tool = Ені { $width } ойық { $diameter } фрезадан тар: жіңішкерек фреза не кеңірек ойық алыңыз.
toolpath-wide-slot-needs-flat = Фрезаның ұшы сфералық: өзінен кең ойықтың түбінде қырлар қалдырады. Ұшы жалпақ фреза алыңыз немесе ойық еніне фреза диаметрін енгізіңіз.
toolpath-overcut-below-zero = Фреза түбінен төмен 0-ге не одан көпке түседі. Берілгені { $overcut }.
toolpath-tabs-of-nothing = Дәнекерлерге 1-ден бастап сан, 0-ден үлкен ені мен биіктігі керек.
toolpath-tabs-past-depth = Биіктігі { $height } дәнекерлер { $depth } тереңдікті кесуге бермейді. Кішірек биіктік енгізіңіз.
toolpath-profile-tabs-too-many = Дәнекерлер контурдың жартысынан көбін алады. Аз не жіңішке дәнекер енгізіңіз немесе жіңішкерек фреза алыңыз.
toolpath-profile-too-many-aside = Бүйірлік өтулерге { $most } сақинадан көп керек болады. Үлкенірек бүйір қадамын енгізіңіз.
toolpath-profile-compensation-on-centreline = Радиус түзетуіне фреза контурдың бүйірінде тұруы керек. Сырттан, іштен, солдан не оңнан таңдаңыз немесе түзетуді CAM-да таңдаңыз.
toolpath-profile-compensation-needs-lead = Радиус түзетуі кірісте қосылып, шығыста өшеді. Түзу не доға кіріс пен шығысты таңдаңыз.
toolpath-profile-compensation-with-relief = Радиус түзетуімен ішкі бұрыштарды кесіп тастауға болмайды. Дөңгеленген бұрыштарды не CAM-дағы түзетуді таңдаңыз.
toolpath-profile-compensation-with-tabs = Тіректегі түзетумен контур басталатын бұрыштағы дәнекерге көтерілуге болмайды. Басқа кіру нүктесін таңдаңыз, дәнекерлерді тарылтыңыз не түзетуді CAM-да немесе тозуға таңдаңыз.
toolpath-profile-compensation-gouges = Тірек { $chain } контурын { $diameter } фреза радиусына жылжыта алмайды: ішкі доға не бұрыш фрезадан тар. Кішірек фреза не CAM-дағы түзетуді алыңыз.

tooling-not-a-file = Фрезалар немесе материалдар кітапханасы — бір файл, бума емес.
tooling-too-big = Кітапхана { $limit } байттан үлкен: ол оқылмады.
tooling-not-text = Кітапхана мәтін емес: оны мәтін өңдегішінде ашып, UTF-8 етіп сақтаңыз.
tooling-not-ron = Кітапхана { $line }-жолда, { $column }-бағанда оқылмайды: { $wrong }.
tooling-newer = Кітапхана { $format } пішімінде, бағдарлама оқитыннан жаңа: бағдарламаны жаңартыңыз.
tooling-bad-id = Кітапхананың идентификаторы бос немесе шеттерінде бос орын бар: оны беріңіз.
tooling-bad-key = «{ $key }» кілті кілт емес: кіші латын әріптерін, сандар мен сызықшаларды қолданыңыз.
tooling-key-twice = Кітапхананың екі жазбасының кілті «{ $key }»: әрқайсысына өзінікін беріңіз.
tooling-not-written = Кітапхананы мәтін ретінде жазу мүмкін болмады.
tooling-cutter-refused = «{ $key }» фрезасы: { $why }
tooling-material-unread = «{ $key }» материалы: { $why }
cam-tool-gone = Таңдалған құрал енді кестеде де, сөреде де жоқ: басқасын таңдаңыз.
post-number-axis = координата
post-number-feed = беріс
post-number-spindle = шпиндель айналымы
post-number-dwell = кідіріс уақыты
post-block-start = Бастау блогы
post-block-safe-start = Қауіпсіз бастау блогы
post-block-tool-change = Құрал ауыстыру блогы
post-block-end = Аяқтау блогы
post-plane-xy = XY
post-plane-xz = XZ
post-plane-yz = YZ
post-cycle-drill = бұрғылау
post-cycle-drill-dwell = кідіріспен бұрғылау
post-cycle-peck = бұрғыны шығарып бұрғылау
post-cycle-chip-break = жоңқаны сындырып бұрғылау
post-cycle-tap = метчикпен бұранда кесу
post-cycle-tap-left = метчикпен сол бұранда кесу
post-cycle-feed-out = беріліспен шығатын развертка
post-cycle-feed-out-dwell = кідірісі бар, беріліспен шығатын развертка
post-coolant-flood = сұйықпен салқындату
post-coolant-mist = тұманмен салқындату
post-controller-not-a-file = Тірек — бір файл, бума емес. Тірек файлының өзін таңдаңыз.
post-controller-too-big = Тірек файлы { $limit } байттан үлкен. Басқа файлды емес, тірек файлын таңдаңыз.
post-controller-not-text = Тірек файлы мәтін емес. Мәтін ретінде сақталған тірек файлын таңдаңыз.
post-controller-not-ron = Тірек файлы оқылмайды, { $line } жол, { $column } баған: { $wrong }.
ron-file-unknown-word = мұнда { $word } деген сөз жоқ, тек мыналар болады: { $known }
ron-file-missing-field = осында аяқталатын жазбада { $field } жетіспейді
ron-file-field-twice = { $field } екі рет берілген
ron-file-spelling = жақшаларды, үтірлерді, тырнақшаларды және мәннің өзін тексеріңіз
ron-file-too-big = Файл { $limit } байттан үлкен: ол оқылмайды.
ron-file-not-text = Файл мәтін емес: оны мәтін өңдегішінде ашып, UTF-8 ретінде сақтаңыз.
ron-file-not-ron = Файл { $line }-жолда, { $column }-бағанда оқылмайды: { $wrong }.
post-controller-bad-id = Тіректі тануға идентификатор жоқ. Оны файлда беріңіз.
post-controller-bad-extension = Тірек файлының кеңейтімінде тек әріптер мен цифрлар болады. Кеңейтімді файлда түзетіңіз.
post-controller-bad-file-name = Файл аттары кемінде екі латын әрпінен басталып, олардан кейін сегіз таңбаға орын қалуы керек. Файлдағы `file_name` мәнін түзетіңіз.
post-controller-bad-number-format = «{ $role }» пішімі нүктеден кейін алтыдан көп таңба сұрайды немесе оған дейін бірде-бір цифр жоқ. Пішімді файлда түзетіңіз.
post-controller-template-unclosed = { $block }, { $line } жол: { $at } таңбадағы жақша жабылмаған. Оны файлда жабыңыз.
post-controller-template-stray-brace = { $block }, { $line } жол: { $at } таңбадағы жабатын жақшаның ашатыны жоқ. Жақшаны файлдан алып тастаңыз.
post-controller-template-unknown = { $block }, { $line } жол: { $name } деген орын жоқ. Атын файлда түзетіңіз.
post-controller-call-unclosed = «{ $cycle }» циклін шақыру: { $at } таңбадағы жақша жабылмаған. Оны файлда жабыңыз.
post-controller-call-stray-brace = «{ $cycle }» циклін шақыру: { $at } таңбадағы жабатын жақшаның ашатыны жоқ. Жақшаны файлдан алып тастаңыз.
post-controller-call-unknown = «{ $cycle }» циклін шақыру: бұл циклде { $name } деген мән жоқ. Атын файлда түзетіңіз.
post-controller-sweep-out-of-range = Бір кадрдың ең кең доғасы 0-ден үлкен, 360 градустан аспауы керек. Оны файлда түзетіңіз.
post-controller-sag-not-positive = Кесінділермен жазылған доғалардың ауытқуы нөлден үлкен болуы керек. Оны файлда түзетіңіз.
post-controller-bad-line-numbers = Кадр нөмірлеріне нөлден үлкен қадам және ең үлкенінен аспайтын бірінші нөмір керек. Оларды файлда түзетіңіз.
post-controller-bad-program-number = Бағдарлама нөмірінде он цифрдан көп болмайды, ең үлкен нөмір нөлден үлкен. Оны файлда түзетіңіз.
post-controller-bad-replacement = Түсініктемедегі тыйым салынған таңбаның орнына қойылатын таңба басылатын және өзі тыйым салынбаған болуы керек. Оны файлда түзетіңіз.
post-refused-arc-not-writable = Тірек { $plane } жазықтығындағы доғаны жазбайды. Оны жазатын тіректі таңдаңыз немесе доғаларды кесінділермен жазуға рұқсат беріңіз.
post-refused-arc-too-many-pieces = Доға { $most } кадрдан көп алар еді. Бір кадрда кеңірек доғаға немесе кесінділермен жазылған доғалардың үлкенірек ауытқуына рұқсат беріңіз.
post-refused-out-of-order = Операция бағдарламасында жүрістердің реті бұзылған. Бұл қате туралы хабарлаңыз.
post-refused-cycle-not-writable = Тірек «{ $cycle }» циклін орындамайды. Тірекке циклді жүрістермен жазуға рұқсат беріңіз.
post-refused-number-out-of-format = { $value } саны ({ $role }) тірек оқитыннан ұзын. Көбірек цифр оқитын тіректі таңдаңыз немесе бөлшекті нөлге жақындатыңыз.
post-refused-line-too-long = { $line } жолда { $length } таңба бар, ал тірек { $max } таңбадан артық оқымайды. Операция атын немесе тірек блогын қысқартыңыз.
post-refused-line-numbers-exhausted = Бағдарламада { $max } дейінгі нөмірлерден көп кадр бар. Нөмірлерді қайта бастауға рұқсат беріңіз немесе операцияны бөліңіз.
post-refused-program-number = Бағдарлама нөмірі { $number } тіректің ең үлкен нөмірі { $max } мәнінен жоғары. { $max } аспайтын нөмірді таңдаңыз.
post-refused-coolant-not-writable = Тіректе «{ $coolant }» үшін сөз жоқ. Салқындатуды өшіріңіз немесе ондай сөзі бар тіректі таңдаңыз.
post-refused-offset-not-writable = Тіректе { $index } нөмірлі ығысу жоқ. Тіректе бар ығысуды таңдаңыз.
post-refused-compensation-not-read = Тірек радиус түзетуін (G41, G42) оқымайды. Контурға CAM-дағы түзетуді не оны оқитын тіректі таңдаңыз.
post-refused-compensation-no-room = Кіру немесе шығу жолы тірек оқитын соңғы таңбадан қысқа, сондықтан радиус түзетуі (G41, G42) онда қосылмайды. Кіру мен шығу ұзындығын арттырыңыз.
post-refused-no-tool = { $block } құралды атайды, ал бағдарлама құралды ауыстырмайды. Құрал ауыстыруды қосыңыз немесе оны блоктан алып тастаңыз.
post-refused-no-spindle-speed = { $block } шпиндель айналымын атайды, ал бағдарлама шпиндельді қоспайды. Шпиндельді қосыңыз немесе айналымды блоктан алып тастаңыз.
post-controller-bad-offsets = Нөмірленген ығысуларға нөлден үлкен сан және 65535-тен аспайтын нөмірлер керек. Оларды файлда түзетіңіз.
cam-machine-generic-router = Фрезер (кез келген өлшем)
cam-machine-generic-mill = Фрезерлік станок (кез келген өлшем)
cam-machine-typical-3018 = Үстел үсті 3018 (үлгілік)
cam-machine-typical-hobby = Хобби-портал (үлгілік)
cam-machine-typical-workshop = Шеберхана порталы (үлгілік)
cam-machine-typical-bench-mill = Үстел үсті фрезер (үлгілік)
cam-machine-typical-vmc = Өңдеу орталығы (үлгілік)
toolpath-class-single-flute = бір тісті фрезалар
toolpath-class-compression = компрессиялық фрезалар
toolpath-class-ball = сфералық фрезалар
toolpath-remark-from-preset = Режимдер фрезаның өз режимдерінен алынды.
toolpath-remark-spindle-held = Фреза { $asked } айн/мин сұрайды, станок { $held } береді: беріліс соның айналымымен есептелді.
toolpath-remark-spindle-assumed = Станоктың айналымдары белгісіз: материал { $asked } айн/мин сұрайды, { $held } ұсынылды. Станокты «Станокты таңдау» командасымен таңдаңыз.
toolpath-remark-too-fast = Шпиндельдің ең аз айналымы — { $held }, ал бұл материалға { $asked } керек: фреза күйіп кетеді. Кішірек фрезаны немесе баяуырақ шпиндельді таңдаңыз.
toolpath-remark-feed-held = Фреза { $asked } мм/мин беріліс сұрайды, станок { $held } береді.
toolpath-remark-chip-thin = Жоңқа { $chip }, { $low } шегінен жұқа: фреза кеспейді, үйкеледі. Айналымды азайтыңыз немесе берілісті көбейтіңіз.
toolpath-body-not-positive = Құралдың өлшемі — { $size }. 0-ден үлкен өлшем енгізіңіз.
toolpath-shorter-than-flutes = Құралдың ұзындығы { $length } тістерінің ұзындығынан { $flutes } аз. Үлкенірек ұзындық енгізіңіз.
toolpath-preset-twice = Фрезаның екі режимі бір материалға берілген. Біреуіне басқа материал таңдаңыз.
toolpath-preset-refused = Фреза режимі оқылмайды. Оның сандарын қайта енгізіңіз.
toolpath-preset-chip = Фреза режиміндегі жоңқа оқылмайды: ең жұқасын ең қалыңынан аспайтын, екеуін де 0-ден үлкен беріңіз.
toolpath-preset-spindle = Фреза режиміндегі жылдамдық оқылмайды: 0-ден үлкен жылдамдық не айналым, не 0-ден үлкен және 1-ден аспайтын үлес беріңіз.
toolpath-preset-plunge = Фреза режиміндегі ену оқылмайды: берілістің 0-ден үлкен және 1-ден аспайтын үлесін беріңіз.
machine-problem-not-a-file = Станок — бір файл, бума емес. Станок файлының өзін таңдаңыз.
machine-problem-too-big = Станок файлы { $limit } байттан үлкен. Басқа файлды емес, станок файлын таңдаңыз.
machine-problem-not-text = Станок файлы мәтін емес. Мәтін ретінде сақталған станок файлын таңдаңыз.
machine-problem-not-ron = Станок файлы оқылмайды, { $line } жол, { $column } баған: { $wrong }.
machine-problem-newer = Станок файлы жаңарақ бағдарламаның { $format } пішімінде. Оны оқу үшін бағдарламаны жаңартыңыз.
machine-problem-bad-id = Станокты тануға идентификатор жоқ. Оны файлда беріңіз.
machine-problem-bad-controller = Станок тіректі атамайды. Файлда оның тірегінің идентификаторын беріңіз.
machine-problem-travel-not-positive = Осьтің жүрісі нөлден үлкен болуы керек. Оны файлда түзетіңіз.
machine-problem-plate-not-positive = Үстелдің өлшемі нөлден үлкен болуы керек. Оны файлда түзетіңіз.
machine-problem-spindle-range-bad = Шпиндельдің айналымы нөлден үлкен, ең азы ең көбінен аспауы керек. Оларды файлда түзетіңіз.
machine-problem-rate-not-positive = Бос немесе ең үлкен жұмыс беруі нөлден үлкен болуы керек. Оны файлда түзетіңіз.
machine-problem-no-pockets = Құрал ауыстырғышқа кемінде бір ұя керек. Оны файлда түзетіңіз.
machine-problem-change-time = Құрал ауыстыру уақыты нөл секундтан көп болуы керек. Оны файлда түзетіңіз.
machine-problem-nose-bad = Файлдағы шпиндель мұрны: { $why } Мұны файлда түзетіңіз.
cam-path-past-travel = Жол { $axis } бойымен { $path } жүреді, осьтің { $travel } жүрісінен асады. Жұмысты баптауларға бөліңіз немесе үлкенірек станок таңдаңыз.
cam-speed-past-spindle = Шпиндельге { $speed } айн/мин берілген, оның { $min }-{ $max } айн/мин ауқымынан тыс. Операцияның айналымын өзгертіңіз.
cam-feed-past-machine = { $way } бойымен { $feed } мм/мин беруі станок онда беретіннен, { $most } мм/мин, жылдам. Операцияның беруін азайтыңыз.
cam-tool-past-pockets = { $number } құралы ауыстырғыштың { $pockets } ұясынан тыс. { $pockets } дейінгі нөмірді таңдаңыз.
cam-tool-not-of-library = Құрал кітапханадан алынбаған: оны операция жолағында өзгертіңіз.
cam-tool-library-gone = Құрал алынған кітапхана немесе оның фрезасы енді сөреде жоқ.

## Clamps, holders and collisions of the Machining

cam-no-such-fixture = Бұл қысқыш өңдеуде енді жоқ.
cam-fixture-unchanged = Қысқыш сұралғандай: өзгертетін ештеңе жоқ.
cam-part-is-fixture = Бұл бөлшек дайындаманы қысқыш ретінде ұстайды. Алдымен қысқышты алыңыз.
cam-fixture-size-out-of-range = { $size } өлшемі жарамайды: ол нөлден үлкен және { $most } мәнінен аспауы керек.
cam-fixture-too-far = Қысқыш дайындамадан { $off } қашықтықта тұр — кез келген үстелден алыс. Оны жақынырақ қойыңыз.
cam-fixture-inside-stock = Қысқыш дайындаманың ішінде тұр. Тақтайшаны дайындаманың үстіне, ернеу мен болтты оның жанына қойыңыз.
cam-fixture-copy-machined = Бұл бөлшек баптауда өңделеді, сондықтан қысқыш бола алмайды. Қысқыш денесін бөлек әкеліңіз.
cam-step-fixture-add = Қысқыш қою
cam-step-fixture-change = Қысқышты өзгерту
cam-step-fixture-remove = Қысқыштарды алу
toolpath-holder-empty = Ұстағыштың сатылары жоқ.
toolpath-holder-too-many-steps = Ұстағыштың { $count } сатысы бар, ең көбі { $most } рұқсат.
toolpath-holder-step-not-positive = Ұстағыштың { $size } өлшемі нөлден үлкен болуы керек.

## Өңдеу бағдарламалары

cam-program-number-range = { $number } нөмірі сәйкес емес: бағдарлама нөмірі 1-ден 99999-ға дейін.
cam-program-empty = Бағдарламада бірде-бір операция жоқ: кемінде біреуін белгілеңіз немесе бағдарламаны жойыңыз.
cam-program-not-of-setup = Бұл операция басқа баптаудан: бағдарлама тек өз баптауының операцияларын ұстайды.
cam-program-gone = Бұл бағдарлама өңдеуде енді жоқ.
cam-program-unchanged = Бағдарлама сұралғандай: өзгертетін ештеңе жоқ.
cam-program-setup-changed = Бағдарлама өз баптауында қалады: басқа баптауда бағдарлама қосыңыз.
cam-programs-folder-not-beside = Бағдарламалар қалтасы жоба файлының қасында, одан сегіз қалтадан жоғары емес жерде болуы керек.
cam-programs-folder-unchanged = Бағдарламалар онсыз да осы қалтаға жазылады.
cam-step-program-add = Бағдарлама қосу
cam-step-program-change = Бағдарламаны өзгерту
cam-step-program-remove = Бағдарламаларды жою
cam-step-programs-folder = Бағдарламалар қалтасын таңдау

## Баптау картасы

cam-sheet-file = Баптау картасы
cam-sheet-title = { $setup } - баптау картасы
cam-sheet-project = Жоба
cam-sheet-machine = Станок
cam-sheet-controller = Тірек
cam-sheet-programs = Бағдарламалар
cam-sheet-day = Жазылған күні
cam-sheet-language = kk
cam-sheet-waits = Баптау картасы траекториялар мен суреттер дайын болғанда өзі жазылады.
cam-sheet-drawing = Баптау картасы: { $of } траектория мен суреттің { $done } дайын
cam-sheet-busy = Басқа баптаудың картасы әлі сызылуда ({ $done } / { $of }). Мұны одан кейін жазыңыз.
cam-sheet-picture-refused = Баптаудың суреті салынбады: { $why }
cam-sheet-stock-zero = Дайындама және нөл
cam-sheet-stock-size = Дайындама
cam-sheet-length = { $value }
cam-sheet-material = Материал
cam-sheet-material-none = Таңдалмаған
cam-sheet-zero = Бөлшектің нөлі
cam-sheet-offset = Нөлдің ығысуы
cam-sheet-side = Өңдеу
cam-sheet-side-top = Бөлшектің үстінен
cam-sheet-side-bottom = Бөлшектің астынан, аударылған
cam-sheet-picture-corner = Үстелдегі дайындама, алдыңғы бұрыштан
cam-sheet-picture-top = Үстелдегі дайындама, жоғарыдан
cam-sheet-operations = Операциялар
cam-sheet-tools = Құралдар
cam-sheet-operation-count = Операциялар саны
cam-sheet-tool-count = Құралдар саны
cam-sheet-time-total = Есептік уақыт
cam-sheet-time-cutting = Кесу
cam-sheet-time-rapids = Бос жүрістер
cam-sheet-time-not-counted = Есепке кірмейді
cam-sheet-time-changes = Құрал ауыстыру
cam-sheet-changes-told = { $count }, барлығы { $time }
cam-sheet-changes-untold = { $count }, уақыты есепке алынбады: станокта ауыстыру қанша созылатыны айтылмаған
cam-sheet-changes-no-machine = { $count }, уақыты есепке алынбады: станок таңдалмаған
cam-sheet-not-counted = Қол қадамдары
cam-sheet-col-number = №
cam-sheet-col-operation = Операция
cam-sheet-col-tool = Құрал
cam-sheet-col-spindle = Шпиндель
cam-sheet-col-feed = Беріліс
cam-sheet-col-plunge = Ену
cam-sheet-col-bottom = Төменгі Z
cam-sheet-col-coolant = Салқындату
cam-sheet-col-time = Уақыт
cam-sheet-col-tool-number = №
cam-sheet-col-cutter = Фреза
cam-sheet-col-reach = Үстінен тереңдігі
cam-sheet-col-stickout = Шығыңқылығы
cam-sheet-col-operations = Операциялар
cam-sheet-rpm = { $value } айн/мин
cam-sheet-feed = { $value } мм/мин
cam-sheet-tool-number = T{ $number }
cam-sheet-stickout-untold = Берілмеген
cam-sheet-stickout-short = T{ $number } { $told } шығып тұр, ал дайындаманың үстінен { $reach } төмен кеседі: оны цангадан әрі шығарыңыз
cam-sheet-before = { $number }-операция алдында: { $words }
cam-sheet-touch-on-faced = { $number }-операция: фрезамен тегістелген бетке тиіп, сол жерге Z нөлін қойыңыз
cam-sheet-change-by-hand = Фрезалар қолмен ауыстырылады: Z орнату үшін әр жаңа фрезаны тигізіңіз, оның цангадан шығуы басқа
cam-sheet-checked-by = Баптаған
cam-sheet-count = { $count }
cam-sheet-setup = Баптау
cam-sheet-side-face = Бөлшектің таңдалған беті
cam-sheet-stock-kind = Дайындама түрі
cam-sheet-nothing-worked = Баптауда өңдейтін операция жоқ: баптау картасы бос болар еді. Операция қосыңыз немесе оны жұмысқа қайтарыңыз.
cam-sheet-path-missing = Баптаудың бір операциясының траекториясы әлі дайын емес: баптау картасы оны күтеді.

## Операциялар үлгілері
tooling-record-refused = «{ $key }» жазбасы: { $why }
cam-template-no-operation = Үлгіде кемінде бір операция болуы керек: жоспардың операцияларын белгілеңіз.
cam-template-too-many = Үлгіде ең көбі { $most } қадам болады.
cam-template-holds-geometry = Үлгінің { $step }-қадамы бөлшектің геометриясын сақтайды.
cam-template-step-refused = Үлгінің { $step }-қадамы: { $why }
cam-step-lay-template = Үлгіні қолдану

## Операциялардың көшірмелері
cam-copies-bad = Операция көшірмелері — 2-ден { $most }-ге дейін, нөлдік емес қадаммен немесе бұрышпен.
cam-aside-copied = Дайындаманың шетіне дейінгі өтулері бар контур бір рет кесіледі: көшірмеде ол қалған көшірмелерді кесіп тастар еді. «Бүйірлік өтулер» ішінен «Біреу» таңдаңыз немесе дайындаманы басқа операциямен алыңыз.
cam-step-change-copies = Массив
toolpath-moved-mirrored = Траектория көшірмесін айналы бейнелеуге болмайды: ілеспе фрезерлеу қарсы фрезерлеуге айналар еді.

# The surface of the parts a cutter is dropped onto
toolpath-surface-no-triangles = Баптау бөлшектерінде өңдейтін бет жоқ. Денесі бар бөлшекті таңдаңыз.
toolpath-surface-not-finite = Бөлшектің { $triangle } үшбұрышының төбесі бүлінген. Бөлшекті қайта импорттаңыз.
toolpath-surface-no-cutter = Мұндай теріс әдіп фрезаның өзінен үлкен. Нөлге жақынырақ мән енгізіңіз.
toolpath-surface-no-tolerance = Дәлдік нөлден үлкен болуы керек.
toolpath-surface-no-box = Өңдеу аймағының өлшемі жоқ. Бөлшек пен дайындаманы тексеріңіз.
toolpath-surface-too-fine = { $tolerance } дәлдігі мұндай үлкен аймақ үшін тым ұсақ. Дәлдікті үлкейтіңіз.
toolpath-surface-loop = Деңгейдің контуры тұйықталмады. Дәлдікті сәл өзгертіп, бұл бөлшек туралы хабарлаңыз.
toolpath-stopped = Жол есебі тоқтатылды.

# The finishing of a surface by levels and along its joints
toolpath-slopes-out-of-range = { $from } бастап { $to } дейінгі еңістер аралық құрамайды. Оларды ретімен, 0-ден 90 градусқа дейін енгізіңіз.
toolpath-scallop-out-of-range = Қыр биіктігі { $height } рұқсат етілген мәндерден тыс. { $least } бастап { $most } дейінгі мәнді енгізіңіз.
toolpath-leave-below-zero = { $leave } әдібі нөлден кіші: 0 немесе одан үлкен мән енгізіңіз
toolpath-passes-past-most = Бұрыш жанына ең көбі { $most } өту салынады
toolpath-corner-out-of-range = { $corner } бұрышын беруге болмайды. { $least } бастап { $most } дейінгі бұрышты енгізіңіз.
toolpath-part-over-retract = Бөлшек { $part } дейін көтеріледі, бұл беріліс басталатын { $feed } биіктігінен жоғары. Кері шығу биіктігін көтеріңіз.
toolpath-waterline-nothing-steep = Берілген биіктіктерде { $from } бастап { $to } дейінгі еңісті қабырға жоқ. Еңіс аралығын кеңейтіңіз немесе төменгі деңгейді түсіріңіз.
toolpath-waterline-piece-not-laid = Деңгей контурын құру мүмкін болмады. Дәлдікті сәл өзгертіп, бұл бөлшек туралы хабарлаңыз.
toolpath-pencil-no-joint = Фреза барлық ішкі бұрыштарға жетеді. Үлкенірек фреза алыңыз немесе үлкенірек бұрыш енгізіңіз.
toolpath-stepover-past-tool = Бүйірлік қадам { $stepover } жолдар арасында жолақтар қалдырады: бұл фреза үшін ол { $most } мәнінен аспайды.
toolpath-engraved-depth-not-positive = { $depth } ою тереңдігі ештеңе кеспейді. Нөлден үлкен тереңдік енгізіңіз.
toolpath-taper-out-of-range = { $taper } конус бұрышы { $ball } шарикке сәйкес келмейді. 0-ден үлкен және 90 градустан кіші бұрыш және фреза диаметрінен кіші шарик енгізіңіз.
toolpath-parallel-nothing = Таңдалған еңістерде бет жоқ. Еңістер аралығын кеңейтіңіз.
toolpath-parallel-too-many-rows = Бетке { $most } жолдан көп керек. Қадамды немесе қыр биіктігін үлкейтіңіз.
toolpath-project-off-part = Бірде-бір қисық бөлшектің үстінде жатқан жоқ. Оның бетінің үстіндегі қисықтарды таңдаңыз.
toolpath-rough-nothing-to-cut = Биіктіктер арасында бөлшектің үстінде материал жоқ. Биіктіктерді, дайындаманы және әдіпті тексеріңіз.
toolpath-rough-not-reached = { $diameter } фреза қалған материалға өте алмайды. Кішірек фреза алыңыз.
toolpath-rough-fine-step-past-step = Ұсақ қадам { $fine } тереңдік қадамынан { $step } кіші емес. Кішірек мән енгізіңіз.
toolpath-rough-too-many-levels = Қаралай өңдеуде { $most } деңгейден көп. Тереңдік қадамын үлкейтіңіз.
toolpath-rough-stepover-leaves-ridges = { $stepover } бүйірлік қадамда фрезаның дөңгелегі биік қырлар қалдырады. { $most } немесе одан аз енгізіңіз.
