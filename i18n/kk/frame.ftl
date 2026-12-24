### The frame of the program: the host of tools, the command registry, plugins, the drawing of the view, the shell
### of panels, settings and the common widgets. { $name } placeholders carry data from the program - keep them.

## qymcad-tool: what the host of tools says

tool-pick-not-taken = Құрал шертілген нәрсені қабылдамайды. Жолақ сұрайтын нәрсені шертіңіз
tool-slot-full = { $count ->
    [one] Бір элемент таңдалған, бұл құрал қабылдайтын сан осы. Таңдалған элементті шертіп босатыңыз, содан соң басқасын таңдаңыз
   *[other] { $count } элемент таңдалған, бұл құрал қабылдайтын сан осы. Таңдалған элементтің бірін шертіп босатыңыз, содан соң басқасын таңдаңыз
}
tool-no-such-item = { $count ->
    [0] Әзірге ештеңе таңдалмаған, сондықтан мән баратын элемент жоқ. Алдымен элементтерді таңдаңыз
    [one] Тек бір элемент таңдалған, сондықтан мән баратын элемент жоқ
   *[other] Тек { $count } элемент таңдалған, сондықтан мән баратын элемент жоқ
}
tool-wants-value = { $field } үшін мән енгізіңіз
tool-nothing-to-apply = Бұл құрал тек өлшейді: қолданатын ештеңе жоқ. Esc оны жабады
tool-nothing-changed = Ештеңе өзгермеді: мәндер бұрынғыдай
tool-session-busy = Құжат ашылып жатыр. Ол ашылған соң қайта қолданыңыз
tool-applying = Алдыңғы қолдану әлі орындалуда. Оның аяқталуын күтіңіз
tool-not-registered = Сұралған құрал бағдарламада жоқ. Бұл туралы Анықтама -> Ақау туралы хабарлау арқылы хабарлаңыз
tool-product-mismatch = Құрал өзі жарияламаған түрдегі нәтиже берді. Бұл туралы Анықтама -> Ақау туралы хабарлау арқылы хабарлаңыз
tool-unknown-key = Құралға ол жарияламаған { $key } кілті жіберілді. Бұл туралы Анықтама -> Ақау туралы хабарлау арқылы хабарлаңыз
tool-no-section = Бұл сұрау тиесілі верстак өшірілген немесе орнатылмаған
tool-registered-twice = { $count ->
    [one] Бір құрал бір атаумен екі рет тіркелген
   *[other] { $count } құрал бір атаумен екі рет тіркелген
}
name-set-numbered = { $name }: жиын { $n } ({ $count })
name-numbered = { $name } ({ $n })

## qymcad-tool: commands

cmd-unknown = Бұл команда бағдарламада жоқ. Бұл туралы Анықтама -> Ақау туралы хабарлау арқылы хабарлаңыз
cmd-needs-sketch = Бұл команда ашық эскизде жұмыс істейді. Алдымен эскизді ашыңыз
cmd-needs-part = Бұл команда бөлшекте жұмыс істейді. Алдымен бөлшекті ашыңыз
cmd-needs-assembly = Бұл команда жинақта жұмыс істейді. Алдымен жинақты ашыңыз
cmd-needs-pick = Команда әрекет ететін нәрсені таңдап, оны қайта іске қосыңыз
cmd-bench-off = Бұл команда өшірілген верстакқа тиесілі. Верстакты баптауларда қосыңыз
cmd-press-without-tool = Бұл перне тек осы батырмасы бар құрал белсенді болғанда жұмыс істейді

## qymcad-tool: the command registry

registry-kind-bench = верстак
registry-kind-tool = құрал
registry-kind-command = команда
registry-kind-action = әрекет
registry-kind-card = карточка
registry-kind-panel = панель
registry-kind-path-switch = жол ауыстырғышы
registry-kind-section = бөлім
registry-kind-section-op = бөлім операциясы
registry-kind-contract = контракт
registry-bench-refused = { $bench } верстагы тіркелмеді: { $why }
registry-bad-spec = { $tool } құралының сипаттамасында ақау бар: { $why }
registry-duplicate = { $what } { $code } екі рет тіркелген
registry-foreign-id = { $bench } верстагы { $what } { $code } нысанын басқа верстактың атымен тіркейді
registry-two-reopeners = Бір түрдегі жазбаны бірнеше құрал қайта ашады: { $tools }. Мұны тек біреуі ғана істей алады
registry-unknown-tool = { $command } командасы бағдарламада жоқ { $tool } құралын іске қосады
registry-missing-article = { $article } анықтама мақаласы аталған, бірақ анықтамада жоқ
registry-missing-word = { $key } кілті көрсетіледі, бірақ каталогта оның ағылшынша сөздері жоқ
registry-action-outside-area = { $command } командасы өз верстагынан тыс жатқан { $action } әрекетін іске қосады
registry-section-on-cad = { $bench } верстагы CAD-тың өзіне тиесілі, сондықтан құжатта өз бөлімін ұстай алмайды
registry-contract-of-no-tool = Бағдарламада жоқ { $tool } құралына контракт берілген
registry-contract-gap = { $tool } құралының контракты толық емес: { $why }
registry-grab-of-no-tool = { $bench } верстагы көріністегі шертуді бағдарламада жоқ { $tool } құралына береді
registry-two-grabs = { $bench } верстагы көріністегі бір шертуге екі құралды атайды
registry-unknown-press = { $command } командасы { $key } батырмасын басады, бірақ мұндай батырма оның верстагының ешбір құралында жоқ
registry-downstream-of-no-tool = { $tool } құралының контракты кейінгі түйіннің құралы ретінде { $downstream } атайды, ал ол бағдарламада жоқ

## qymcad-tool: faults of a tool's description

tool-key-slot = ұяшық
tool-key-field = өріс
tool-key-mode = режим
tool-key-choice = нұсқа
tool-key-switch = ауыстырғыш
tool-key-press = батырма
tool-key-handle = тұтқа
spec-duplicate-key = { $what } { $key } екі рет жарияланған
spec-unknown-key = { $what } { $key } аталған, бірақ жарияланбаған
spec-no-choices = { $key } режимінде нұсқалар жоқ
spec-default-not-a-choice = { $key } режимінің әдепкі мәні оның нұсқаларының бірі емес
spec-kept-without-memory = { $key } өрісі соңғы мәнін сақтайды, бірақ құрал қолданыстар арасында ештеңе сақтамайды
spec-own-field-on-operation = { $key } өрісі өз ауқымын жариялайды, бірақ құрал операция жасайды, ал ауқым операцияға тиесілі
spec-op-field-without-operation = { $key } өрісі операцияның мәнін атайды, бірақ құрал операция жасамайды
spec-field-not-held = { $key } өрісі операция ешбір нұсқасында ұстамайтын мәнді атайды
spec-field-of-other-kind = { $key } өрісі құрал жасайтын операциядан басқа түрдегі операцияның мәнін атайды
spec-slot-takes-nothing = { $key } ұяшығы ештеңе қабылдамайды: ол нәрсенің түрін де, орынды да, жолды да атамайды
spec-slot-of-none = { $key } ұяшығы ең көбі нөл элемент қабылдайды
spec-drag-without-handles = Құрал сүйрегенде қолданылады, бірақ оның сүйрейтін тұтқасы жоқ және көріністегі ешбір сүйреу оны бастамайды, сондықтан ол ешқашан қолданылмайды
spec-action-without-slots = Құрал ұяшықтары толғанда қолданылады, бірақ оның ешбір ұяшығы міндетті емес, сондықтан ол алынған бойда қолданылар еді
spec-reopens-without-operation = Құрал жазбаларды қайта ашады, бірақ операция жасамайды, сондықтан қайта ашылғанды өзгерту мүмкін емес
spec-words-with-number = { $key } мәтін өрісінің әдепкі мәні сан; оның мәтіні құрал басталғанда алынады
spec-handle-on-words = Тұтқа { $key } мәтін өрісін басқарады, бірақ сүйреу мәтін емес, ұзындық не бұрыш береді
spec-direction-on-arrow = { $key } тұтқасы бағытты басқаратын көрсеткі; бағыт бұру арқылы беріледі, ал бұратын тек сақина
# A fault of a tool spec: a handle driving each item of a field that is not given per item.
spec-items-of-one-field = Тұтқа { $key } өрісінің әр мәнін басқарады, ал ол слоттың әр мәніне емес, бір рет беріледі
spec-product-set-too-few = Бірнеше түрдің бірін жасайтын құрал кемінде екі түрді атайды; жалғыз түр өзі ретінде жарияланады
spec-product-set-twice = Құрал жасайтын түрлердің арасында бір түр екі рет аталған
spec-product-set-nested = Құрал жасайтын түрлердің ішінде түрлердің басқа жиыны бар

## qymcad-tool: gaps of a tool's contract

contract-other-tool = Контракт басқа құралға жазылған
contract-no-wrong-picks = Құрал таңдауларды қабылдайды, бірақ контракт ешбір қате таңдауды сипаттамайды
contract-no-typical = Контрактта { $key } өрісінің әдеттегі мәні жоқ
contract-typical-of-no-field = Контракт құралда жоқ { $key } өрісі үшін әдеттегі мән береді
contract-mode-of-no-mode = Контракт құралда жоқ { $key } режим нұсқасын сипаттайды
contract-undo-not-one-step = Құрал құжатты әр қолдануға дәл бір аталған болдырмау қадамынсыз өзгертеді
contract-node-not-reopened = Қайта ашылғанда құрал түйіннің басқа түрін қайтарады немесе ештеңе қайтармайды
contract-view-tool-changes = Құрал тек көріністі өзгертеді немесе ештеңені өзгертпейді, бірақ контракт құжаттың өзгеруін күтеді
contract-no-upstream = Құрал түйін жасайды, бірақ контракт алдыңғы түйіннің өзгеруін сипаттамайды
contract-no-dependency = Құрал түйін жасайды, бірақ контракт оған тәуелді кейінгі түйінді сипаттамайды
contract-skip-contradicted = Контракт тексеруді бұл құралға сәйкес келмейтін себеппен өткізіп жібереді
contract-switch-of-no-switch = Контракт құралда жоқ { $key } ауыстырғышын сипаттайды
contract-no-words = Контрактта { $key } мәтін өрісінің мәтіні жоқ
contract-words-of-no-field = Контракт құралдың мәтін өрісі емес { $key } үшін мәтін береді
contract-reopened-of-no-field = Контракт қайта ашылған жазбада { $key } үшін мән тереді, бірақ құралда мұндай өріс жоқ немесе ол ештеңені қайта ашпайды
contract-press-of-no-press = Контракт құрал жолағында жоқ { $key } батырмасын басады
contract-item-of-no-field = Контракт әр элементке мән қабылдамайтын { $key } өрісі үшін әр элементке мән береді
contract-held-of-no-slot = Контракт { $key } ұяшығын шертулермен толтырады, бірақ құралда мұндай ұяшық жоқ
contract-sequence-without-slots = Контракт ұяшығы жоқ құралға шертулер тізбегін береді, сондықтан шерту ештеңе алмайды
contract-mode-without-case = { $key } режим таңдауының контрактта жағдайы жоқ
contract-no-contexts = Құрал құжатты өзгертеді, бірақ контракт жұмыс ортасының бірін де сипаттамайды
contract-no-curve-case = Құрал эскиз қисықтарын алады, бірақ контракт { $key } қисық түрінің жағдайын сипаттамайды
contract-curve-of-no-slot = Контракт { $key } қисық түрін сипаттайды, бірақ құралдың бір де ұяшығы эскиз қисықтарын алмайды

## qymcad-value: codes (names of tools, commands, fields and workbenches)

code-empty = Код бос бола алмайды
code-bad-start = Код кіші латын әрпінен немесе цифрдан басталады, «{ $found }» таңбасынан емес
code-bad-char = Кодта тек кіші латын әріптері, цифрлар және дефистер болады; «{ $found }» олардың бірі емес
code-too-long = Кодтың ұзындығы ең көбі { $limit } таңба
code-reserved = { $code } коды бағдарламаның өзіне сақталған. Басқасын таңдаңыз

## qymcad-plugin-host: why a plugin was not loaded

plugin-refused-no-manifest = Қалтада manifest.ron жоқ, сондықтан бұл плагин емес
plugin-refused-twice = { $plugin } идентификаторы бар басқа плагин жүктеліп қойған, сондықтан бұл плагин өткізіліп жіберілді. Екі қалтаның бірін алып тастаңыз
plugin-refused-no-english = Плагинде ағылшынша сөздер жоқ, ал кез келген тіл жетпеген сөзді ағылшын тілінен алады. Плагинді толық күйінде орнатыңыз
plugin-refused-not-component = Плагин файлы WebAssembly компоненті емес. Осы бағдарламаға арналған плагинді орнатыңыз
plugin-refused-imports-unasked = Плагин манифесі сұрамаған интерфейстерді шақырады: { $capabilities }
plugin-refused-imports-foreign = Плагинге бұл бағдарлама бермейтін нәрсе керек: { $imports }
plugin-refused-not-granted = Плагинге берілмеген рұқсаттар керек: { $capabilities }. Оларды баптаулардағы плагин жолында беріңіз немесе плагинді өшірулі қалдырыңыз
plugin-refused-imports-mismatched = Плагин өзі атаған нұсқаға емес, плагин интерфейсінің басқа пішініне жасалған. Бағдарламаның осы нұсқасына арналған плагинді орнатыңыз
plugin-refused-missing-exports = Плагинде әр плагин беретін нәрсе жоқ: іске қосылуы, құралдары және верстак жауаптары
plugin-refused-start-faulted = Плагин іске қосылу кезінде істен шықты: { $fault }
plugin-refused-start-refused = Плагин іске қосылудан бас тартты: { $said }
plugin-start-refused-unreadable = Плагин іске қосылудан бас тартты, ал оның себебін оқу мүмкін болмады
plugin-no-engine = Бұл компьютерде плагиндер жұмыс істей алмайды. Бағдарлама оларсыз жұмысын жалғастырады

## qymcad-plugin-host: the manifest

plugin-manifest-malformed = Манифесті оқу мүмкін емес: { $line }-жол, { $column }-баған: { $wrong }
plugin-manifest-bad-id = { $id } плагин идентификаторы кіші әріптерден, цифрлардан және дефистерден тұратын vendor.name пішінінде емес
plugin-manifest-bad-version = { $version } плагин нұсқасы major.minor.patch пішінінде емес (мысалы, 1.2.0)
plugin-manifest-api-not-served = Плагин плагин интерфейсінің { $api } нұсқасына жасалған; бұл бағдарлама { $served } нұсқасын қолдайды. Бағдарламаның осы нұсқасына арналған плагинді орнатыңыз
plugin-manifest-bad-component = { $path } жолы плагин қалтасынан шығады немесе файлдың салыстырмалы жолы емес
plugin-manifest-bad-origin = { $origin } мекенжайы https://host не https://host:port пішінінде емес
plugin-manifest-asked-twice = Манифест бір рұқсатты екі рет сұрайды: { $capability }

## qymcad-plugin-host: what a plugin may be granted

plugin-may-read = Құжатты оқи алады
plugin-may-change = Құжатты өзгерте алады
plugin-may-show = Верстактарды, командаларды, құралдарды, панельдерді және карточкаларды көрсете алады
plugin-may-reach = Манифесінде көрсетілген интернет мекенжайларына қосыла алады
plugin-may-listen = Осы компьютерден оған манифесінде көрсетілген порттар арқылы қосылуға болады
plugin-may-log = Бағдарлама журналына жаза алады
plugin-may-word = Өз хабарларын интерфейс тіліне аудара алады

## qymcad-plugin-host: how a call of a running plugin failed

plugin-faulted = { $plugin } плагині: { $fault }. Келесі шақыруда ол қайтадан іске қосылады
plugin-fault-out-of-time = Плагин { $hook } шақыруына уақытында жауап бермеді және тоқтатылды
plugin-fault-trap-unreachable = Плагин { $hook } ішінде өз қатесінен тоқтады
plugin-fault-trap-out-of-bounds = Плагин { $hook } ішінде құлады: ол өз жадынан тыс оқыды не жазды
plugin-fault-trap-stack = Плагин { $hook } ішінде құлады: оның стегі толып кетті
plugin-fault-trap-arithmetic = Плагин { $hook } ішінде құлады: нөлге бөлу немесе ауқымнан тыс сан
plugin-fault-trap-other = Плагин { $hook } ішінде құлады
plugin-fault-answer-state = Плагин { $hook } шақыруына оқылмайтын құрал күйімен жауап берді
plugin-fault-answer-slot-value = Плагин { $hook } шақыруына оқылмайтын таңдалған мәнмен жауап берді
plugin-fault-answer-code = Плагин { $hook } шақыруына жарамсыз немесе өзі тіркемеген атаумен жауап берді
plugin-fault-answer-phrase = Плагин { $hook } шақыруына бөліктері бір-біріне дұрыс кірмейтін хабармен жауап берді
plugin-fault-answer-request = Плагин { $hook } шақыруына бұл бағдарлама өткізбейтін немесе жазбаларды қате түрімен атайтын сұраумен жауап берді
plugin-fault-answer-handle = Плагин { $hook } шақыруына бағдарлама ешқашан бермеген немесе жойылған дескриптормен жауап берді
plugin-fault-no-instance = Плагинді қайта іске қосу мүмкін болмады
plugin-still-thinking = { $plugin } плагині әлі алдыңғы жауаппен жұмыс істеп жатыр. Оның аяқталуын күтіңіз
plugin-other-words = Басқа плагиннің хабары
plugin-hook-unserved = Плагин мұны бермейді
plugin-state-unwritable = Құрал күйін плагинге беру мүмкін емес
plugin-state-unreadable = Плагин өз құралының күйін оқи алмады
plugin-reopen-not-carried = Бағдарламаның бұл нұсқасында бұл жазбаны плагин құралы қайта аша алмайды
plugin-door-timed-out = Плагин құжатты сұрады, бірақ терезе уақытында жауап бермеді. Команданы қайта іске қосыңыз

## qymcad-plugin-host: registering workbenches, commands and tools

plugin-register-too-late = Плагин өз верстактарын, командалары мен құралдарын тек іске қосылу кезінде тіркейді
plugin-register-unreadable = Плагин { $code } ретінде тіркейтін нәрсені оқу мүмкін емес
plugin-register-duplicate = { $code } екі рет тіркелген
plugin-register-unknown-bench = { $code } верстагын бұл плагин тіркемеген
plugin-register-missing-icon = { $icon } таңбашасы плагин файлдарының арасында жоқ
plugin-register-missing-article = { $article } анықтама мақаласы плагин файлдарының арасында жоқ
plugin-register-needs-write = { $tool } құралы құжатты өзгертеді, бірақ плагинге құжатты өзгертуге рұқсат жоқ
plugin-register-unknown-tool = Команда плагин тіркемеген { $tool } құралын іске қосады
plugin-register-contract-not-carried = Бағдарламаның бұл нұсқасы { $tool } құралының контрактын плагиннен қабылдамайды

## qymcad-plugin-host: changes of the document by a plugin

plugin-step-name = { $plugin } плагинінен: { $step }
plugin-request-unreadable = Плагин сұрауын оқу мүмкін емес
plugin-request-not-carried = Бағдарламаның бұл нұсқасы плагин сұрауын өткізбейді
plugin-write-in-hook = Плагин сұраққа жауап беріп жатып құжатты өзгертпек болды; ол құжатты тек командадан не әрекеттен өзгерте алады
plugin-step-open = Плагиннің бір қадамы ашық тұр; басқасын бастамас бұрын ол оны аяқтауы керек
plugin-step-name-unreadable = Плагин қадамының атауын оқу мүмкін емес
plugin-step-expired = Плагин қадамы тым ұзақ ашық тұрды және болдырылмады
plugin-step-moved = Плагин қадамы ашық тұрғанда құжат өзгерді, сондықтан қадам болдырылмады
plugin-step-gone = Плагин қадамы жабылып қойған

## qymcad-plugin-host: the network

plugin-net-bad-url = Плагин { $url } мекенжайын сұрады, бұл жарамды https мекенжайы емес
plugin-net-origin-not-asked = Плагин { $origin } мекенжайын сұрады, бірақ ол манифесінде көрсетілмеген
plugin-net-person-refused = Плагинге { $origin } мекенжайына қосылуға рұқсат жоқ. Оны баптаулардағы плагин жолында рұқсат етуге болады
plugin-net-too-big = Желіден келген жауап плагин үшін тым үлкен
plugin-net-timed-out = Желі уақытында жауап бермеді. Қосылымды тексеріп, қайталап көріңіз
plugin-net-failed = { $origin } мекенжайына қосылу мүмкін болмады. Қосылымды тексеріп, қайталап көріңіз
plugin-listen-port-not-asked = Плагин { $port } порты арқылы қосылуды сұрады, бірақ ол манифесінде көрсетілмеген
plugin-listen-not-carried = Бағдарламаның бұл нұсқасы плагиндер үшін { $port } портын ашпайды

## qymcad-gpu: why the graphics card does not draw

gpu-no-adapter = Бұл терезені бейнелей алатын графикалық адаптер табылмады. Көбінесе графикалық драйвер орнатылмаған немесе орнатылғаны жұмыс істемейді. Графикалық драйверді орнатыңыз не жаңартыңыз
gpu-device-not-opened = Видеокартаны ашу мүмкін болмады: { $driver }. Графикалық драйверді жаңарту көмектесуі мүмкін
gpu-samples-unsupported = Видеокарта { $samples } үлгілі тегістеумен бейнелей алмайды. Баптауларда тегістеудің басқа деңгейін таңдаңыз
gpu-device-lost = Графикалық драйвер видеокартаны ажыратып алды: { $driver }. Бағдарламаны қайта іске қосыңыз; қайталанса, графикалық драйверді жаңартыңыз
gpu-device-destroyed = Видеокарта бейнелеуді тоқтатты: { $driver }. Бағдарламаны қайта іске қосыңыз
gpu-out-of-memory = Видеокартаның жады таусылды: { $driver }. Видеокартаны пайдаланатын басқа бағдарламаларды жабыңыз немесе модельдің бір бөлігін жасырыңыз
gpu-call-refused = Видеокарта бейнелеу шақыруын қабылдамады: { $driver }. Бұл туралы Анықтама -> Ақау туралы хабарлау арқылы хабарлаңыз
gpu-driver-failed = Графикалық драйвер істен шықты: { $driver }. Графикалық драйверді жаңарту көмектесуі мүмкін

## qymcad-raster: why a picture was not made

picture-empty = { $width } x { $height } пиксельдік сурет бос: екі жағы да нөлден үлкен болуы керек
picture-too-large = { $width } x { $height } пиксельдік сурет тым үлкен: ең көбі { $most } пиксельге рұқсат етіледі
picture-pixels-mismatch = { $width } x { $height } пиксельдік суретке { $given } пиксель берілді
picture-unreadable = Файл бұл бағдарлама оқитын PNG суреті емес ({ $bytes } байт)
picture-not-written = { $width } x { $height } пиксельдік суретті PNG ретінде жазу мүмкін болмады
picture-nothing-shown = Ештеңе көрсетілмеген, сондықтан суретке түсіретін ештеңе жоқ. Алдымен денені көрсетіңіз
picture-unfinished = Бейнелеу жартылай тоқтады, сондықтан сурет аяқталмады. Қайталап көріңіз
picture-not-drawn = Сурет алынатын { $width } x { $height } пиксельдік кадр әлі бейнеленбеген
picture-card-lost = Видеокарта сызуды тоқтатты: көріністі енді процессор сызады. Карта қайта сызуы үшін бағдарламаны қайта іске қосыңыз
window-card-lost = Видеокарта жауап бермей қалды, ал басқасында терезе ашылмайды. Бағдарлама жұмысын аяқтады. Сақталмаған жұмыс келесі іске қосқанда ұсынылады
picture-card-faulted = Суретті бейнелеу кезінде видеокарта істен шықты. Қайталап көріңіз; қайталанса, графикалық драйверді жаңартыңыз
free-words = { $text }

## qymcad-viewport: the axis triad beside the navigation cube

viewport-axis-x = X
viewport-axis-y = Y
viewport-axis-z = Z

## qymcad-shell: panels, cards and dialogs

shell-unknown-panel = { $panel } панелі жоқ
shell-not-in-layout = { $panel } панелі мәзірде не терезенің ортасында тұр, оны жылжытуға, жасыруға не өлшемін өзгертуге болмайды
shell-panel-pinned = { $panel } панелі терезенің өз шетінде тұрады
shell-panel-never-hidden = { $panel } панелін жасыруға болмайды
shell-over-only-top-bottom = Көріністің үстінде тек жоғарғы не төменгі панель тұра алады; { $panel } панелі бүйірде тұр
shell-unknown-dialog = { $dialog } диалогы жоқ
shell-contribution-taken = { $contribution } тіркеліп қойған
shell-panel-taken = { $panel } панелі тіркеліп қойған
shell-card-taken = { $card } карточкасы тіркеліп қойған
shell-dialog-taken = { $dialog } диалогы тіркеліп қойған

## qymcad-settings and qymcad-ui: settings

settings-language-follow = Жүйедегідей

## qymcad-ui: fields, lists and help

field-comes-to = = { $value }{ $unit }
field-path-join = { $outer } -> { $inner }
frame-field-refused = { $field }: { $why }
field-step-down = Бір қадамға азайту
field-step-up = Бір қадамға арттыру
words-list-more = { $n ->
    [one] және тағы біреуі
   *[other] және тағы { $n }
}
help-list-number = { $number }.
help-picture-missing = { $path } суретін көрсету мүмкін емес

## qymcad-words: joining a list

list-join = { $head }, { $tail }

## qymcad-diag - the run journal, the crash report and the problem report

# A run journal file could not be written, set aside or cleared
diag-journal-not-written = Жұмыс журналын жазу мүмкін болмады. Дискіде бос орын бар-жоғын тексеріңіз.
# A crash report file could not be written
diag-report-not-written = Апат туралы есепті жазу мүмкін болмады. Дискіде бос орын бар-жоғын тексеріңіз.
# Report a problem: the folder for the gathered files could not be created
report-folder-not-made = Есепке арналған қалтаны жасау мүмкін болмады.
# Report a problem: the ticked picture of the window was not gathered
report-missing-screenshot = Терезенің суреті тіркелмеді.
# Report a problem: the ticked build and machine details were not gathered
report-missing-environment = Нұсқа және жүйе туралы мәліметтер тіркелмеді.
# Report a problem: the ticked last crash file was not gathered
report-missing-crash = Соңғы апат файлы тіркелмеді: ол жоқ немесе оны оқу мүмкін болмады.
# Report a problem: the ticked document was not gathered
report-missing-document = Құжат тіркелмеді: ол сақталмаған немесе оның файлын оқу мүмкін болмады.
# Report a problem: a file to attach could not be read
report-not-read = Тіркелетін файлды оқу мүмкін болмады.

## qymcad-fonts - a font file that was not taken

# A font file chosen by the person cannot be read
font-unreadable = { $path } қаріп файлын оқу мүмкін болмады. Файлдың бар екенін және бағдарламаға оны оқуға рұқсат барын тексеріңіз.
# A font file past the size limit, sizes in whole megabytes
font-too-big = { $path } файлы { $megabytes } МБ алады, ал қаріп файлы ең көбі { $limit } МБ ала алады. Қаріп файлын таңдаңыз.
# A file chosen as a font holds no font face
font-not-a-font = { $path } файлы қаріп емес. TTF, OTF немесе TTC файлын таңдаңыз.

## qymcad-home - the person's files and resources

# Saving over or removing a resource that is built into the program
home-built-in-kept = { $id } бағдарламаға кірістірілген: оны өзгертуге немесе жоюға болмайды.
home-import-id-held = Сізде { $id } бұрыннан бар: оның атын өзгертіңіз немесе жойыңыз, содан кейін қайта импорттаңыз.
# Saving a resource whose content carries another id than the one asked
home-bytes-not-the-item = Мазмұн { $id } емес: онда басқа идентификатор жазылған. Ештеңе сақталмады.
# The reason inside a read, write or remove failure: the data is damaged
home-cause-damaged = файл зақымдалған
# The reason inside a read, write or remove failure: no permission
home-cause-denied = қол жеткізуге рұқсат жоқ
# The reason inside a read, write or remove failure: the name is taken
home-cause-exists = мұндай файл бұрыннан бар
# The reason inside a read, write or remove failure: no space left
home-cause-full = диск толы
# The reason inside a read, write or remove failure: nothing at the path
home-cause-not-found = файл немесе қалта табылмады
# The reason inside a read, write or remove failure: any other system error
home-cause-other = жүйе бас тартты
# The reason inside a read, write or remove failure: a read-only disk
home-cause-read-only = диск тек оқуға арналған
# Saving a resource whose id cannot become a file name
home-id-not-a-name = { $id } файл атауы ретінде қолданылмайды. Әріптер мен сандардан тұратын атау таңдаңыз.
# Writing a folder whose file name points outside it
home-name-leaves-folder = { $name } атауы өз қалтасынан тыс жерге апарады. .. белгісі жоқ және қиғаш сызықпен басталмайтын атау қолданыңыз.
# The system gives the program no per-user folder
home-no-folder = Жүйе бағдарламаға пайдаланушы файлдарына арналған қалта бермеді: баптаулар мен ресурстар сақталмайды.
# Every numbered name for a new file is taken
home-no-free-name = Бос файл атауы қалмады. Ескі көшірмелерді жойып немесе атын өзгертіп, қайталаңыз.
# Writing to a path that has no folder above it
home-no-parent = { $path } жолында жазатын қалта жоқ. Қалта ішіндегі жолды таңдаңыз.
# Removing a resource that is not among the person's own
home-no-such-resource = { $id } табылмады.
# A program of the system (file manager, browser) could not be started
home-os-start-failed = { $program } бағдарламасын іске қосу мүмкін болмады. Оның орнатылғанын тексеріңіз.
# Removing a resource whose file lies outside its folder
home-outside-folder = { $path } ресурстар қалтасынан тыс жатыр, сондықтан жойылмайды.
# A file or folder could not be read; the cause is one of the home-cause-* words
home-read-failed = { $path } оқылмады: { $cause }.
# A file or folder could not be removed; the cause is one of the home-cause-* words
home-remove-failed = { $path } жойылмады: { $cause }.
# A resource past its size limit, the limit in whole kilobytes
home-too-big = { $path } көлемі { $kilobytes } КБ-тан асады, сондықтан оқылмайды.
# A file of a resource folder with an extension given to the kind by mistake (a theme zipped as .zip)
home-wrong-extension = { $path } оқылмайды: бұл қалтаның файлдары { $wanted } кеңейтімімен аяқталуы тиіс.
# A resource folder holding more files than its kind allows
home-too-many-files = { $limit ->
    [one] { $path } ішінде { $limit } файлдан артық бар, сондықтан ол оқылмайды.
   *[other] { $path } ішінде { $limit } файлдан артық бар, сондықтан ол оқылмайды.
}
# A file or folder could not be written; the cause is one of the home-cause-* words
home-write-failed = { $path } жазылмады: { $cause }.
# Saving a folder where the kind keeps a file, or a file where it keeps a folder
home-wrong-shape = { $id } түрі сәйкес емес: файлдың орнына қалта немесе қалтаның орнына файл берілген.

## qymcad-icons - the manifest of an icon theme

# An icon theme manifest that is not RON text
icon-manifest-not-ron = Жинақ манифесін оқу мүмкін болмады: { $line }-жолда, { $column }-бағанда қате: { $wrong }.
# A required field of the manifest is empty; the field is its caption
icon-manifest-empty = { $field } өрісі бос. Оны толтырыңыз.
# A field of the manifest past its length; the translation tag is empty for the manifest's own text
icon-manifest-too-long = { $limit ->
    [one] { $field } өрісі ({ $locale } аудармасы) { $limit } таңбадан ұзын. Оны қысқартыңыз.
   *[other] { $field } өрісі ({ $locale } аудармасы) { $limit } таңбадан ұзын. Оны қысқартыңыз.
}
# The theme id breaks its character rule
icon-manifest-id-characters = Жинақ идентификаторында тек кіші латын әріптері, сандар, дефис пен астын сызу белгісі болады, ол әріппен немесе санмен басталып, аяқталуы керек.
# A one-line field of the manifest carries a line break or a control character
icon-manifest-control-characters = { $field } өрісінде ({ $locale } аудармасы) жол ауысуы немесе басқару таңбасы бар. Оны жойыңыз.
# A field of the manifest stacks combining marks over one letter
icon-manifest-stacked-marks = { $field } өрісінде ({ $locale } аудармасы) бір әріптің үстінде бірнеше диакритикалық белгі тұр. Артығын жойыңыз.
# The manifest carries more translations than allowed
icon-manifest-too-many-translations = { $limit ->
    [one] Манифесте { $limit } аудармадан артық бар. Артығын жойыңыз.
   *[other] Манифесте { $limit } аудармадан артық бар. Артығын жойыңыз.
}
# A translation of the manifest is keyed by something that is not a language tag
icon-manifest-bad-locale = { $tag } тіл коды емес. en немесе pt-BR сияқты код жазыңыз.
# The manifest could not be turned into text
icon-manifest-not-written = Жинақ манифесін жазу мүмкін болмады.

## qymcad-icons - an SVG file of an icon theme that is refused

# The viewBox is not four numbers
icon-svg-bad-viewbox = { $line }-жол, { $column }-баған: viewBox төрт саннан тұрмайды.
# A DOCTYPE or an entity declaration
icon-svg-doctype = { $line }-жол, { $column }-баған: DOCTYPE немесе мән жариялауына рұқсат жоқ.
# An attribute of an editor's metadata
icon-svg-editor-attribute = { $line }-жол, { $column }-баған: { $name } редактор атрибутына рұқсат жоқ. Файлды қарапайым SVG ретінде сақтаңыз.
# A namespace of an editor's metadata
icon-svg-editor-namespace = { $line }-жол, { $column }-баған: { $name } редактор аттар кеңістігіне рұқсат жоқ. Файлды қарапайым SVG ретінде сақтаңыз.
# A viewBox without a positive width and height
icon-svg-empty-viewbox = { $line }-жол, { $column }-баған: viewBox ені мен биіктігі оң емес.
# An event handler attribute such as onclick
icon-svg-event-handler = { $line }-жол, { $column }-баған: { $name } оқиға өңдеушісіне рұқсат жоқ.
# A CSS @import or url() that reaches outside the file
icon-svg-external-css = { $line }-жол, { $column }-баған: стиль файлдан тыс бірдеңе жүктейді (@import немесе url()); бұған рұқсат жоқ.
# A reference outside the file
icon-svg-external-reference = { $line }-жол, { $column }-баған: сілтеме файлдан тыс жерге апарады; тек файл ішіндегі сілтемеге рұқсат бар, мысалы #shape.
# An element the policy forbids (script, foreign object, editor metadata)
icon-svg-forbidden-element = { $line }-жол, { $column }-баған: { $name } элементіне рұқсат жоқ.
# No svg root element
icon-svg-missing-root = { $line }-жол, { $column }-баған: svg түбірлік элементі жоқ.
# No viewBox on the root
icon-svg-missing-viewbox = { $line }-жол, { $column }-баған: түбірлік элементте viewBox жоқ.
# More than one root element
icon-svg-multiple-roots = { $line }-жол, { $column }-баған: файлда бірден көп түбірлік элемент бар.
# The cleaner cannot make the file pass
icon-svg-needs-manual-repair = { $line }-жол, { $column }-баған: файлды автоматты түрде тазалау мүмкін емес. Оны SVG редакторында түзетіңіз.
# An icon whose viewBox is not square
icon-svg-not-square = { $line }-жол, { $column }-баған: таңбашаның viewBox-ы шаршы болуы керек.
# A file that is not UTF-8 text
icon-svg-not-utf8 = { $line }-жол, { $column }-баған: файл UTF-8 мәтіні емес.
# Text that is not well-formed XML
icon-svg-not-xml = { $line }-жол, { $column }-баған: мәтін дұрыс XML емес.
# A NUL byte in the file
icon-svg-nul-byte = { $line }-жол, { $column }-баған: файлда NUL байты бар, ал SVG мәтінінде ол болмайды.
# Text, CDATA or a reference outside the root element
icon-svg-outside-root = { $line }-жол, { $column }-баған: мазмұн түбірлік элементтен тыс тұр.
# A processing instruction
icon-svg-processing-instruction = { $line }-жол, { $column }-баған: өңдеу нұсқауына рұқсат жоқ.
# An embedded raster image
icon-svg-raster-image = { $line }-жол, { $column }-баған: ендірілген растрлық суретке рұқсат жоқ; таңбашаны векторлық пішіндермен салыңыз.
# The root element is another element
icon-svg-root-not-svg = { $line }-жол, { $column }-баған: түбірлік элемент svg емес, { $name }.
# A javascript: address
icon-svg-script = { $line }-жол, { $column }-баған: javascript: мекенжайына рұқсат жоқ.
icon-file-too-big = Файл белгіше бола алатыннан үлкен.
icon-file-not-text = Файл мәтін емес.
# A colour variable not written --name
icon-svg-token-not-dashed = { $line }-жол, { $column }-баған: түс айнымалысы --name түрінде жазылуы керек.
# A var( without its closing parenthesis
icon-svg-token-unclosed = { $line }-жол, { $column }-баған: var( жабатын жақшасы жоқ.
# A colour token without a fallback colour
icon-svg-token-without-fallback = { $line }-жол, { $column }-баған: түс токенінің қосалқы түсі жоқ. var(--name, #rrggbb) түрінде жазыңыз.
# var() nested deeper than ten levels
icon-svg-tokens-too-deep = { $line }-жол, { $column }-баған: var() он деңгейден терең кірістірілген.
# An SVG file past the size of its use, the limit in bytes
icon-svg-too-big = { $limit ->
    [one] { $line }-жол, { $column }-баған: файл { $limit } байттан үлкен.
   *[other] { $line }-жол, { $column }-баған: файл { $limit } байттан үлкен.
}
# The root element is not closed
icon-svg-unclosed-root = { $line }-жол, { $column }-баған: түбірлік элемент жабылмаған.
# An entity that is neither one of the five XML ones nor a character reference
icon-svg-undeclared-entity = { $line }-жол, { $column }-баған: жарияланбаған мән; тек XML-дің бес мәні мен таңба сілтемелеріне рұқсат бар.
# A closing tag with nothing open
icon-svg-unexpected-close = { $line }-жол, { $column }-баған: жабатын тег ештеңені жаппайды.
# A colour token the program does not have
icon-svg-unknown-token = { $line }-жол, { $column }-баған: бағдарламада { $name } түс токені жоқ.
# An xml:base attribute
icon-svg-xml-base = { $line }-жол, { $column }-баған: xml:base атрибутына рұқсат жоқ.

## qymcad-icons - an icon theme package or folder that is refused

# A file of a theme package that inflates far past its packed size
icon-theme-bomb = Пакеттегі { $path } файлы сығылған күйінен әлдеқайда үлкен болып ашылады. Пакет ашылмады.
# A file of a theme package larger than any file a theme carries
icon-theme-file-too-big = Пакеттегі { $path } файлы таңбашалар жинағы үшін тым үлкен.
# A folder of an icon theme could not be read
icon-theme-folder-not-read = Таңбашалар жинағының қалтасын оқу мүмкін болмады.
# The manifest.ron of a theme is not UTF-8 text
icon-theme-manifest-not-text = Жинақтың manifest.ron файлы UTF-8 мәтіні емес.
# The manifest.ron of a theme is larger than any manifest
icon-theme-manifest-too-big = Жинақтың manifest.ron файлы тым үлкен.
# A theme without its manifest.ron
icon-theme-no-manifest = Жинақта manifest.ron файлы жоқ.
# A theme package could not be written
icon-theme-not-written = Таңбашалар жинағының пакетін жазу мүмкін болмады.
# A file taken for a theme package whose archive cannot be read
icon-theme-not-zip = Файл таңбашалар жинағының пакеті емес: оның мұрағаты оқылмайды.
# A theme package larger than any package
icon-theme-too-big = Таңбашалар жинағының пакеті тым үлкен.
# A theme package with more files than any theme
icon-theme-too-many-files = Пакетте таңбашалар жинағында болуы мүмкін файлдардан көп файл бар.
# All files of a theme package together unpack past the limit
icon-theme-unpacked-too-big = Пакет файлдары бірге таңбашалар жинағына рұқсат етілгеннен көп көлемге ашылады.
# A path in a theme package that climbs out of the theme or is absolute
icon-theme-unsafe-path = Пакетте жинақтан тыс жерге апаратын { $path } жолы бар. Пакет ашылмады.

## qymcad-jobs - background work and its end

# The name of a background job: saving a copy for recovery
job-kind-autosave = Автосақтау
# The name of a background job: writing a file of another format
job-kind-export = Экспорттау
# The name of a background job: reading a file of another format
job-kind-import = Импорттау
# The name of a background job: checking placed bodies for interference
job-kind-interference = Қиылысуды тексеру
# The name of a background job: opening a project file
job-kind-load = Ашу
# The name of a background job: one long calculation
job-kind-question = Есептеу
# The name of a background job: loading the exact shapes of imported bodies after an open
job-kind-raise-imports = Импортталған денелерді жүктеу
# The name of a background job: rebuilding the bodies and placements
job-kind-rebuild = Қайта құру
# The name of a background job: recognising the faces of a mesh for a preview
job-kind-recognise = Беттерді тану
# The name of a background job: saving the project
job-kind-save = Сақтау
# The name of a background job: building the preview of the command in hand
job-kind-trial = Алдын ала қарау
# The name of a background job: looking for and removing the autosaves the program keeps
job-kind-upkeep = Өз файлдарын реттеу
# A job that never ran: the program was closing
job-not-run = { $job }: іске қосылмады, бағдарлама жабылып жатыр.
# A stop asked for a job that is no longer running
job-not-running = Бұл тапсырма енді орындалмайды.
# A stop asked for a job that is all or nothing
job-not-stoppable = { $job }: жартылай тоқтатуға болмайды. Аяқталуын күтіңіз.
# A job ended with an internal error
job-panicked = { $job }: ішкі қатемен аяқталды. Құжатты жаңа атаумен сақтап, ақау туралы хабарлаңыз.
# A job stopped at the person's request
job-stopped = { $job }: тоқтатылды.

## qymcad-library - parts library and templates

# A category file of the parts library that does not read
library-category-broken = Кітапхана санатының файлын оқу мүмкін болмады.
# A library category given without its folder
library-category-unnamed = Кітапхана санатына өз қалтасы керек.
# A file put into the parts library that is not a QymCAD document
library-not-a-bundle = Файл QymCAD құжаты емес, сондықтан кітапханаға қосылмайды.
# A library part without a name or a category
library-part-unnamed = Кітапхана бұйымының атауы не санаты жоқ. Атау енгізіп, санат таңдаңыз.
# A file taken for a template that is not a QymCAD document
template-not-a-document = Файл QymCAD құжаты емес, сондықтан үлгі бола алмайды.
# A template without a name
template-unnamed = Үлгінің атауы жоқ. Үлгі атауын енгізіңіз.

## qymcad-scheme - a colour scheme file or change that is refused

# Changing a built-in colour scheme
scheme-built-in-is-fixed = Кірістірілген түс сұлбасын өзгертуге болмайды. Көшірмесін жасап, соны өзгертіңіз.
# A colour scheme given a blank name
scheme-name-empty = Сұлба атауы бос. Атау енгізіңіз.
# Every numbered copy name of a colour scheme is taken
scheme-no-free-id = Сұлбаның жаңа көшірмесіне бос атау қалмады. Ескі көшірмелерді жойып, қайталаңыз.
# A colour scheme file with neither an id nor a name
scheme-no-id-nor-name = Сұлба файлында идентификатор да, атау да жоқ.
# A folder given where a colour scheme is one file
scheme-not-a-file = Түс сұлбасы қалта емес, бір файл болуы керек.
# A colour scheme file that is not RON text
scheme-not-ron = Сұлба файлын оқу мүмкін болмады: { $line }-жолда, { $column }-бағанда қате: { $wrong }.
# A colour scheme file that is not text
scheme-not-text = Сұлба файлы мәтін емес.
# A colour scheme could not be turned into text
scheme-not-written = Түс сұлбасын жазу мүмкін болмады.
# A shading number of a scheme outside 0..1; the number is named by its caption
scheme-shading-out-of-range = «{ $what }» мәні 0 мен 1 аралығында болуы керек.
# A colour scheme file past the size limit, the limit in bytes
scheme-too-big = { $limit ->
    [one] Сұлба файлы { $limit } байттан үлкен.
   *[other] Сұлба файлы { $limit } байттан үлкен.
}
# A colour name in a scheme file the program does not know
scheme-unknown-colour = Бағдарламада { $name } түсі жоқ. Жазылуын тексеріңіз.

## qymcad-settings - choices, the settings file and refused changes

# Binding a key to an action no row declares
hotkeys-no-such-action = Перне тағайындалатын { $action } әрекеті жоқ.
# Settings, autosave interval: the value zero
settings-autosave-off = Өшірулі
# Settings, where the buttons of the bar stand
settings-bar-align-centre = Ортасында
# Settings, where the buttons of the bar stand
settings-bar-align-end = Соңында
# Settings, where the buttons of the bar stand
settings-bar-align-start = Басында
# Settings, lines of buttons in the bar
settings-bar-lines-one = Бір
# Settings, lines of buttons in the bar
settings-bar-lines-two = Екі
# A settings file that does not read and could not be moved aside; factory settings are used
settings-file-broken = { $path } баптаулар файлы зақымдалған және оны { $aside } жолына жылжыту мүмкін болмады. Зауыттық баптаулар қолданылады.
# A settings file that does not read, moved aside; factory settings are used
settings-file-put-aside = { $path } баптаулар файлы зақымдалған еді, ол { $aside } жолына жылжытылды. Зауыттық баптаулар қолданылады.
# Settings, antialiasing samples
settings-msaa-eight = 8x
# Settings, antialiasing samples
settings-msaa-four = 4x
# Settings, antialiasing samples
settings-msaa-two = 2x
# A change of a setting the program does not have
settings-no-such-row = Мұндай баптау жоқ.
settings-row-not-a-code = { $name } баптауы ешбір құрал оқи алмайтындай аталған.
# The settings could not be turned into text for their file
settings-not-written = Баптауларды { $path } файлына жазу мүмкін болмады.
# Load from a file: the file is not a settings profile
settings-profile-broken = { $path } файлы баптаулар профилі емес. «Файлға сақтау» арқылы жазылған файлды таңдаңыз.
# Load from a file: the file is larger than any settings profile
settings-profile-too-big = { $path } файлы баптаулар профилі үшін тым үлкен.
# A change of a choice setting to a choice it does not have
settings-unknown-choice = Бұл баптауда { $code } нұсқасы жоқ.
# A number outside the range of its setting; the reason says the range
settings-value-refused = «{ $setting }» мәні қабылданбады: { $why }
# A stored number outside its range, put back to the factory value at load
settings-value-reset = «{ $setting }» сақталған мәні рұқсат етілген шектен шықты, зауыттық мәнге қайтарылды.
# A change of a setting with a value of another kind
settings-wrong-kind = Бұл баптау мұндай түрдегі мәнді қабылдамайды.

## qymcad-threads - the threads of a calculation

# One item of a parallel calculation ended with an internal error; items counted from 1
threads-item-panicked = Есептеудің { $index }-элементі ішкі қатемен аяқталды.
# One item of a parallel calculation got no answer; items counted from 1
threads-item-unanswered = Есептеудің { $index }-элементіне жауап болмады.
# No thread of a calculation could be started
threads-no-thread-started = Бағдарлама есептеу ағындарын іске қоса алмады (сұралғаны: { $count }). Жадты босату үшін басқа бағдарламаларды жауып, қайталаңыз.

## qymcad-update - why the update check got no answer

# The update site answered with an error status
update-failure-http = Жаңарту сайты { $status } қатесімен жауап берді. Кейінірек қайталаңыз.
# The thread of the update check could not be started
update-failure-no-thread = Жаңартуларды тексеруді іске қосу мүмкін болмады. Жадты босату үшін басқа бағдарламаларды жауып, қайталаңыз.
# An install that cannot ask for updates itself (a sandbox without network)
update-failure-not-in-this-install = Бұл орнату жаңартуларды өзі тексере алмайды. Бағдарламаны орнатылған тәсілмен жаңартыңыз.
# The update site answered with something other than the release record
update-failure-not-our-record = Жаңарту сайты күтпеген жауап берді. Кейінірек қайталаңыз.
# The update site did not answer within the time allowed
update-failure-timeout = Жаңарту сайты уақытында жауап бермеді. Желіге қосылымды тексеріп, қайталаңыз.
# The answer of the update site was longer than any release record
update-failure-too-big = Жаңарту сайты тым көп дерек жіберді. Кейінірек қайталаңыз.
# No network, an address that does not resolve, or a refused connection
update-failure-unreachable = Жаңарту сайтына қосылу мүмкін болмады. Желіге қосылымды тексеріңіз.

## qymcad-view - the names of standard views

# View cube and status line: a view from a corner of the cube
view-corner = Бұрыштан көрініс
# View cube and status line: a view from an edge of the cube
view-edge = Қырдан көрініс
# View cube and status line: the home view
view-home = Бастапқы көрініс
