### Error messages. The core reports a CODE; these are the words for it.
### { $name } placeholders carry data from the core — keep them, they are not decoration.

## Operation failed in the geometry kernel.
## The hint in parentheses is the usual cause — it saves a support round-trip.

## The operation needs the real OCCT kernel (a stub answered).
## The user normally never sees these — they mean the build has no kernel.

## Inputs that are missing or stale

## Reference planes

## Values that make no sense

error-surface-does-not-close = Бет-қабат тесікке сәйкес келмейді: { $n } қыр жұпсыз қалды. Шекаралар әртүрлі — жамауды ауыстырылатын бетті шектейтін сол қырлар бойынша құрыңыз

## Threads and augers

warn-edges-dropped = { $asked } қырдың { $dropped } алынбады және өткір қалды; қалғаны жасалды — басқа қырларды не басқа өлшемді таңдау үшін түйінді екі рет шертіңіз
warn-ref-found-by-place = Бұл қадамның сілтемесі атауы бойынша табылмады: орны бойынша немесе ол кесілген жақтың басқа бөлігі ретінде алынды — дұрыс жақ немесе қыр алынғанын тексеріңіз, содан кейін қасиеттерде «Қабылдау» батырмасын басыңыз немесе қайта таңдаңыз
warn-import-kept-as-it-came = Файлдан келген дене тексеруден өтпеді және түзелмеді, сондықтан файлда қалай сақталса, солай қалдырылды; оған жасалатын амал бас тартуы мүмкін — файлды жасаған бағдарламада ашып, қайта шығарыңыз не оның рұқсатын тексеріңіз
warn-built-stepped-back = Өлшемнен сәл ғана кіші салынды, 0,001 %-дан аспайды: дәл осы өлшемде жақ толығымен жоғалады — дәл өлшем маңызды болса, оны осы жақтан сәл кішірек етіңіз

## Isolation: a part owns its geometry

## Results that are empty

## Assembly

## Expressions

error-expr-unknown-char = Белгісіз таңба «{ $what }»
error-expr-unknown-fn = Белгісіз функция «{ $what }»
error-expr-unknown-name = белгісіз атау: { $what } — мұндай параметр жоқ
error-expr-needs-one-arg = { $what }() бір аргумент алады
error-expr-needs-two-args = { $what }() екі аргумент алады
error-expr-expected-paren = «)» күтілді
error-expr-expected-paren-after-args = Аргументтерден кейін «)» күтілді
error-expr-unexpected-token = Күтілмеген таңба { $what }
error-expr-unexpected-end = өрнек тым ерте аяқталады: сан не атау күтілді
error-expr-trailing-input = «{ $what }» жанында артық енгізу
error-expr-not-a-number = Нәтиже сан емес (нөлге бөлу ме?)
error-expr-too-deep = Формула { $limit } деңгейден тереңірек салынған — жақшалар, функциялар, таңбалар немесе дәрежелер бір-бірінің ішінде

## A message from the kernel itself — passed through untranslated: it is diagnostics, not prose.

io-iges-read-failed = IGES: файл оқылмайды ({ $v })
io-iges-not-iges = Бұл IGES емес: файлда IGES құралатын бөлімдердің бірі де жоқ
io-iges-no-curves = IGES: файлда көрсетуге болатын бет те, қисық та жоқ
io-obj-read-failed = OBJ: файл оқылмайды ({ $v })
io-obj-bad-line = OBJ: { $v }-жолды оқу мүмкін болмады
io-obj-bad-index = OBJ: { $v }-жолдағы бет жоқ төбеге сілтейді
io-obj-no-faces = OBJ: файлда бірде-бір бет жоқ
io-obj-no-triangles = OBJ: жазатын ештеңе жоқ
io-obj-write-failed = OBJ: жазу орындалмады ({ $v })
io-ply-read-failed = PLY: файл оқылмайды ({ $v })
io-ply-not-ply = Бұл PLY емес: файл PLY тақырыбынан басталмайды
io-ply-bad-header = PLY: тақырыпты оқу мүмкін болмады
io-ply-truncated = PLY: файл тақырыбында айтылғаннан ерте аяқталады
io-ply-bad-index = PLY: бет жоқ төбеге сілтейді
io-ply-no-faces = PLY: файлда бірде-бір бет жоқ
io-ply-no-triangles = PLY: жазатын ештеңе жоқ
io-ply-write-failed = PLY: жазу орындалмады ({ $v })
io-gltf-read-failed = glTF: файл оқылмайды ({ $v })
io-gltf-not-gltf = Бұл glTF емес: файлда сахна сипаттамасы жоқ
io-gltf-truncated = glTF: екілік файл кесіліп қалған
io-gltf-bad-node = glTF: сахна түйіні жоқ нәрсеге сілтейді
io-gltf-no-positions = glTF: торда төбе координаталары жоқ
io-gltf-bad-index = glTF: үшбұрыш жоқ төбеге сілтейді
io-gltf-bad-accessor = glTF: тор деректері қате сипатталған
io-obj-not-finite-line = OBJ: { $v } жолындағы мән шекті сан емес ({ $w })
io-ply-not-finite-line = PLY: { $v } жолындағы мән шекті сан емес ({ $w })
io-ply-not-finite-vertex = PLY: { $v } төбесінің координатасы ({ $w } байт) шекті сан емес ({ $x })
io-gltf-not-finite = glTF: { $v } аксессорының { $w } элементі ({ $x } байт) шекті сан емес ({ $y })
io-3mf-not-finite-line = 3MF: { $v } жолындағы мән шекті сан емес ({ $w })
io-amf-not-finite-line = AMF: { $v } жолындағы мән шекті сан емес ({ $w })
io-stl-not-finite-line = STL: { $v } жолындағы мән шекті сан емес ({ $w })
io-stl-not-finite-triangle = STL: { $v } үшбұрышының координатасы ({ $w } байт) шекті сан емес ({ $x })
io-xml-too-deep = Файл { $v } деңгейден тереңірек салынған және оқылмайды
io-gltf-no-buffer = glTF: файлда ол атаған екілік бөлік жоқ
io-gltf-bad-buffer = glTF: кірістірілген деректерді декодтау мүмкін емес
io-gltf-missing-buffer = glTF: оның «{ $v }» деректері файлдың жанында жоқ
io-gltf-no-meshes = glTF: сахнада бірде-бір тор жоқ
io-gltf-no-triangles = glTF: жазатын ештеңе жоқ
io-gltf-write-failed = glTF: жазу орындалмады ({ $v })
io-3mf-read-failed = 3MF: файл оқылмайды ({ $v })
io-3mf-not-3mf = Бұл 3MF емес: файл пакет мұрағаты емес
io-3mf-no-model = 3MF: пакетте модель жоқ
io-3mf-bad-model = 3MF: модель қате сипатталған
io-3mf-unknown-unit = 3MF: белгісіз бірлік «{ $v }»
io-3mf-bad-transform = 3MF: түрлендіру қате жазылған
io-3mf-no-object = 3MF: модель жоқ { $v } нысанына сілтейді
io-3mf-bad-index = 3MF: үшбұрыш жоқ төбеге сілтейді
io-3mf-no-meshes = 3MF: модельде бірде-бір тор жоқ
io-3mf-no-triangles = 3MF: жазатын ештеңе жоқ
io-3mf-write-failed = 3MF: жазу орындалмады ({ $v })
io-amf-read-failed = AMF: файл оқылмайды ({ $v })
io-amf-not-amf = Бұл AMF емес: файлда AMF белгілеуі жоқ
io-amf-unknown-unit = AMF: белгісіз бірлік «{ $v }»
io-amf-bad-vertex = AMF: төбе қате жазылған
io-amf-bad-triangle = AMF: үшбұрыш қате жазылған
io-amf-bad-index = AMF: үшбұрыш жоқ төбеге сілтейді
io-amf-bad-constellation = AMF: шоғыр қате сипатталған
io-amf-no-object = AMF: шоғыр жоқ { $v } нысанына сілтейді
io-amf-no-meshes = AMF: файлда бірде-бір тор жоқ
io-amf-no-triangles = AMF: жазатын ештеңе жоқ
io-amf-write-failed = AMF: жазу орындалмады ({ $v })

io-stl-read-failed = STL: файл оқылмайды ({ $v })
io-stl-truncated = STL: файл тақырыбы санаған үшбұрыштар біткенше аяқталып қалады
io-stl-bad-facet = STL: жақты оқу мүмкін болмады
io-stl-no-faces = STL: файлда бірде-бір үшбұрыш жоқ
io-stl-no-triangles = STL: экспорттайтын үшбұрыштар жоқ
io-stl-too-many-triangles = STL: үшбұрыштар тым көп
io-stl-write-failed = STL: жазу орындалмады: { $v }

io-svg-empty-sketch = SVG: эскиз бос
io-svg-too-deep = SVG: сызба { $v } деңгейден тереңірек салынған және оқылмайды
io-svg-write-failed = SVG: жазу орындалмады: { $v }
io-dxf-empty-sketch = DXF: эскиз бос
io-dxf-write-failed = DXF: жазу орындалмады: { $v }
