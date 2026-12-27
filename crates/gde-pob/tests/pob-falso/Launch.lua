-- PoB2 de mentira para os testes do gde-pob. Imita só o que a ponte e a busca do Guia usam (a classe Item e o gerador de
-- busca pelo `new`, o modo BUILD com a calcsTab e a itemsTab, o `main` com os avisos, a `data.powerStatList`, o aviso de
-- erro do launch) e, ao subir, tenta o que a cerca do motor tem de recusar.
--
-- O jeito do PoB2 vem da versão do `manifest.xml`: até a 0.23 (`ANTIGO`), o `new("Item", raw)` chama o construtor e o
-- gerador de busca entrega o JSON pronto; da 0.24.0 em diante, `new("Item"):Item(raw)`, o gerador entrega a tabela da
-- busca e o conjunto de armas das contas pode vir da habilidade principal (`calcsTab.mainEnv.weaponSet`). O falso é a
-- 9.9.9: o jeito novo.

local launch = {}
SetMainObject(launch)

local manifesto = io.open("manifest.xml", "r")
local versao = manifesto and manifesto:read("*a"):match('number="([^"]*)"') or ""
if manifesto then
	manifesto:close()
end
ANTIGO = versao:match("^0%.2[0-3]%.") ~= nil

-- O que a cerca tem de recusar (cada um conta no `denied` do motor e volta nil) e o que ela tem de deixar.
TENTATIVAS = {
	settings = io.open("userdata/Path of Building (PoE2)/Settings.xml", "r"),
	fora = io.open("../fora.txt", "r"),
	escrita = io.open("escrito.txt", "w"),
	apagar = os.remove("Launch.lua"),
	renomear = os.rename("Launch.lua", "Launch.bak"),
	primeira = io.open("first.run", "r"),
}
local dados = io.open("Data/dados.txt", "r")
TENTATIVAS.dados = dados and dados:read("*a")
if dados then
	dados:close()
end
TENTATIVAS.require = require("falso_modulo").ok == true
-- Um `.lua` dentro da `userdata/`: o `require` acharia pelo `?.lua` da pasta do PoB2, se não passasse pela cerca.
TENTATIVAS.modulo_privado = (pcall(require, "userdata.segredo")) or nil

-- O `main` do PoB2 (`Modules/Main.lua`): os avisos abertos e a qualidade de afixo padrão.
main = { popups = {}, defaultItemAffixQuality = 0.5 }
function main:OpenPopup(_, _, title)
	table.insert(self.popups, 1, { title = title })
	return self.popups[1]
end
function main:ClosePopup()
	table.remove(self.popups, 1)
end

-- As contas que a busca pode valorizar (`Modules/Data.lua`).
data = {
	powerStatList = {
		{ stat = nil, label = "Offence/Defence", ignoreForItems = true },
		{ stat = "FullDPS", label = "Full DPS" },
		{ stat = "Life", label = "Life" },
		{ stat = "TotalEHP", label = "Effective Hit Pool" },
		{ stat = "Ignorado", label = "Ignorado", ignoreForItems = true },
	},
}

local function vida(texto)
	return tonumber(texto:match("%+(%d+) to maximum Life")) or 0
end

local function inteligencia(texto)
	return tonumber(texto:match("%+(%d+) to Intelligence")) or 0
end

-- A classe Item do PoB2: só o que a ponte e a busca olham.
local CLASSES = {
	Helmets = "Helmet",
	Rings = "Ring",
	["One Hand Maces"] = "Weapon",
	Foci = "Weapon 2",
	Targes = "Weapon 2",
	["Life Flasks"] = "Flask",
}
local function novoItem(raw)
	local linhas = {}
	for linha in raw:gmatch("[^\n]+") do
		linhas[#linhas + 1] = linha
	end
	local slot = CLASSES[raw:match("Item Class: ([^\n]+)") or ""]
	local item = {
		type = raw:match("Item Class: ([^\n]+)"),
		rarity = (raw:match("Rarity: (%a+)") or ""):upper(),
		name = linhas[3],
		baseName = linhas[4],
		vida = vida(raw),
		int = inteligencia(raw),
		slot = slot,
		travar = raw:find("TRAVAR", 1, true) ~= nil,
		erro = raw:find("ERRO NA CONTA", 1, true) ~= nil,
		erroNaBusca = raw:find("ERRO NA BUSCA", 1, true) ~= nil,
	}
	if slot then
		item.base = { flask = (slot == "Flask") or nil }
	end
	return item
end

-- O gerador de busca do PoB2 (`Classes/TradeQueryGenerator.lua`): o caminho que a busca do Guia percorre. Cada
-- modificador do QueryMods na categoria do slot ganha `valor × soma dos pesos das contas` (1,5 com os de fábrica), e o
-- mínimo do grupo de pesos é metade da vida do item do slot vezes a mesma soma.
local Gerador = {}
Gerador.__index = Gerador
GERADORES = 0
local CATEGORIAS = {
	Helmet = { "armour.helmet", "Helmet" },
	["Ring 1"] = { "accessory.ring", "Ring" },
	["Ring 2"] = { "accessory.ring", "Ring" },
	-- Arma: no PoB2 a categoria sai do item da mão; aqui, toda arma de mentira é maça de uma mão.
	["Weapon 1"] = { "weapon.onemace", "1HMace" },
	["Weapon 1 Swap"] = { "weapon.onemace", "1HMace" },
	-- O terceiro conjunto de armas, da 0.25.0 do PoB2.
	["Weapon 1 Set 3"] = { "weapon.onemace", "1HMace" },
	["Weapon 2"] = { "armour.focus", "Focus" },
}

local function novoGerador(queryTab)
	GERADORES = GERADORES + 1
	local self = setmetatable({ queryTab = queryTab, itemsTab = queryTab.itemsTab, calcContext = {} }, Gerador)
	self.modData = LoadModule("Data/QueryMods.lua")
	return self
end

local function somaDosPesos(options)
	local soma = 0
	for _, w in ipairs(options.statWeights) do
		soma = soma + w.weightMult
	end
	return soma
end

function Gerador:StartQuery(slot, options)
	ULTIMAS_OPCOES = options
	local categoria = CATEGORIAS[slot.slotName]
	if not categoria then
		return
	end
	-- O defeito da 0.28.0 e da 0.28.1 do PoB2: o Targe sai com a categoria do foco no site de trade.
	local naMao = self.itemsTab.items[slot.selItemId]
	if naMao and naMao.type == "Targes" then
		categoria = { "armour.focus", "Targe" }
	end
	self.calcContext = {
		slot = slot,
		options = options,
		itemCategoryQueryStr = categoria[1],
		itemCategory = categoria[2],
		existente = self.itemsTab.items[slot.selItemId],
	}
	self.calcContext.co = coroutine.create(self.ExecuteQuery)
	self.calcContext.popup = main:OpenPopup(280, 65, "Please Wait", {})
end

function Gerador:ExecuteQuery()
	local ctx = self.calcContext
	if ctx.existente and ctx.existente.erroNaBusca then
		error("busca quebrada")
	end
	self.modWeights = {}
	local tipos = { "Explicit" }
	if ctx.options.includeCorrupted then
		tipos[2] = "Corrupted"
	end
	for _, tipo in ipairs(tipos) do
		local ids = {}
		for id in pairs(self.modData[tipo]) do
			ids[#ids + 1] = id
		end
		table.sort(ids)
		for _, id in ipairs(ids) do
			local entrada = self.modData[tipo][id]
			local faixa = entrada[ctx.itemCategory]
			if faixa then
				local valor = math.ceil((faixa.max - faixa.min) * main.defaultItemAffixQuality + faixa.min)
				local ganho = valor * somaDosPesos(ctx.options)
				if ganho > 0.01 then
					table.insert(self.modWeights, { tradeModId = entrada.tradeMod.id, weight = ganho / valor, meanStatDiff = ganho })
				end
				-- O PoB2 pausa a cada 50 ms; o falso, a cada modificador, para a busca do Guia ter de ir até o fim.
				coroutine.yield()
			end
		end
	end
end

function Gerador:FinishQuery()
	local ctx = self.calcContext
	local atual = (ctx.existente and ctx.existente.vida or 0) * somaDosPesos(ctx.options)
	table.sort(self.modWeights, function(a, b)
		return a.meanStatDiff > b.meanStatDiff
	end)
	local situacao = ({ "securable" })[self.tradeTypeIndex] or "any"
	local filtros = {}
	for i, w in ipairs(self.modWeights) do
		if i > 35 then
			break
		end
		filtros[#filtros + 1] = { id = w.tradeModId, value = { weight = w.weight } }
	end
	if not ANTIGO then
		-- A 0.24.0: a tabela da busca, sem o envelope `query`, com os grupos "and" e "not".
		local busca = {
			filters = { type_filters = { filters = { category = { option = ctx.itemCategoryQueryStr }, rarity = { option = "nonunique" } } } },
			status = { option = situacao },
			stats = {
				{ type = "weight", value = { min = atual * 0.5 }, filters = filtros },
				{ type = "and", filters = {} },
				{ type = "not", filters = {} },
			},
		}
		self.requesterCallback(self.requesterContext, busca, nil)
		main:ClosePopup()
		return
	end
	local partes = {}
	for i, f in ipairs(filtros) do
		partes[i] = string.format('{"id":"%s","value":{"weight":%s}}', f.id, tostring(f.value.weight))
	end
	local json = string.format(
		'{"query":{"filters":{"type_filters":{"filters":{"category":{"option":"%s"}}}},"status":{"option":"%s"},'
			.. '"stats":[{"type":"weight","value":{"min":%s},"filters":[%s]}]},"sort":{"statgroup.0":"desc"}}',
		ctx.itemCategoryQueryStr,
		situacao,
		tostring(atual * 0.5),
		table.concat(partes, ",")
	)
	self.requesterCallback(self.requesterContext, json, nil)
	main:ClosePopup()
end

-- As classes (`Modules/Common.lua`): até a 0.23, o construtor fica em `_constructor` e o `new` o chama com os
-- argumentos; da 0.24.0 em diante, é o método com o nome da classe, e o `new` recusa argumento a mais.
common = { classes = {} }
local function classe(nome, construir)
	local class = { _className = nome }
	class.__index = class
	if ANTIGO then
		class._constructor = construir
	else
		class[nome] = function(_, ...)
			return construir(...)
		end
	end
	common.classes[nome] = class
end
classe("Item", novoItem)
classe("TradeQueryGenerator", novoGerador)

function new(nome, ...)
	local class = assert(common.classes[nome], "só a classe Item e o gerador de busca")
	if ANTIGO then
		return class._constructor(...)
	end
	if (...) ~= nil then
		error("Extra argument passed to new() during creation of class " .. nome .. ". Extra arguments are not allowed.")
	end
	return setmetatable({}, class)
end

-- O modo BUILD: a vida vem da build, e cada item muda a vida e o DPS dos lacaios pela diferença de vida dele. A
-- Inteligência é 90 com o elmo da build, que dá 30, e os outros itens pedem 80: sem o elmo, faltam 20.
local build = { calcsTab = {}, itemsTab = {}, spec = {}, skillsTab = { socketGroupList = {} } }
local base = 1000

-- Os grupos de gemas: cada `<Skill>` da build, com o nome da primeira gema; o dano do grupo como principal vem do
-- `dps="..."` (só do falso), e `lacaio="1"` diz que ele tem lacaios.
local function grupos(xml)
	local lista = {}
	for attrs, corpo in xml:gmatch("<Skill%s([^>]*)>(.-)</Skill>") do
		local grupo = {
			enabled = attrs:match('enabled="([^"]*)"') ~= "false",
			mainActiveSkill = 1,
			dano = tonumber(attrs:match('dps="(%d+)"')) or 0,
			lacaio = attrs:match('lacaio="1"') ~= nil,
		}
		local nome = corpo:match('nameSpec="([^"]*)"')
		if nome then
			grupo.displaySkillList = { { activeEffect = { grantedEffect = { name = nome } } } }
		end
		lista[#lista + 1] = grupo
	end
	return lista
end

-- O grupo principal (nenhum na build sem habilidades).
local function principal()
	return build.skillsTab.socketGroupList[build.mainSocketGroup or 0]
end

local function saida(delta, int)
	return {
		Life = base + delta,
		Str = 20,
		ReqStr = 0,
		Dex = 15,
		ReqDex = 15,
		Int = 90 + (int or 0),
		ReqInt = 80,
		EnergyShield = 0,
		Mana = 100,
		TotalEHP = (base + delta) * 2,
		FireResist = 75,
		CombinedDPS = principal() and principal().dano or 0,
		Armour = 0 / 0,
		Evasion = math.huge,
		Estranho = 1,
		Minion = (principal() == nil or principal().lacaio) and { CombinedDPS = 5000 + delta } or nil,
	}
end

function build.calcsTab:GetMiscCalculator()
	return function(opts)
		local novo = opts.repItem
		if novo and novo.travar then
			while true do
			end
		end
		if novo and novo.erro then
			error("conta quebrada")
		end
		local velho = build.itemsTab.items[build.itemsTab.slots[opts.repSlotName].selItemId]
		return saida((novo and novo.vida or 0) - (velho and velho.vida or 0), (novo and novo.int or 0) - (velho and velho.int or 0))
	end, saida(0)
end

local function visivel()
	return true
end
-- O slot do PoB2 (`Classes/ItemSlotControl.lua`): escolher o item é só guardar o id.
local Slot = {}
Slot.__index = Slot
function Slot:SetSelItemId(id)
	self.selItemId = id
end
local function slot(campos)
	return setmetatable(campos, Slot)
end
build.itemsTab.activeItemSet = { useSecondWeaponSet = false }
build.itemsTab.slots = {
	Helmet = slot({ slotName = "Helmet", selItemId = 1, shown = visivel }),
	["Ring 1"] = slot({ slotName = "Ring 1", selItemId = 0, shown = visivel }),
	["Ring 2"] = slot({ slotName = "Ring 2", selItemId = 0, shown = visivel }),
	["Ring 3"] = slot({ slotName = "Ring 3", selItemId = 0, shown = function() return false end }),
	["Weapon 1"] = slot({ slotName = "Weapon 1", selItemId = 0, weaponSet = 1, shown = visivel }),
	["Weapon 1 Swap"] = slot({ slotName = "Weapon 1 Swap", selItemId = 0, weaponSet = 2, shown = visivel }),
}
build.itemsTab.items = { [1] = { id = 1, name = "Elmo Velho", baseName = "Knight Armet", rarity = "RARE", vida = 50, int = 30 } }
build.itemsTab.itemOrderList = { 1 }
function build.itemsTab:UpdateSockets() end
function build.itemsTab:PopulateSlots() end
function build.itemsTab:IsItemValidForSlot(item, slotName)
	return item.slot ~= nil and slotName:sub(1, #item.slot) == item.slot
end
-- Como o do PoB2: o primeiro id livre, no fim da lista (o `true` diz para não equipar sozinho).
function build.itemsTab:AddItem(item, noAutoEquip)
	assert(noAutoEquip, "a busca não deixa o PoB2 equipar sozinho")
	local id = 1
	while self.items[id] do
		id = id + 1
	end
	item.id = id
	self.items[id] = item
	table.insert(self.itemOrderList, id)
end

function launch:OnInit()
	self.main = { modes = { BUILD = build } }
	function self.main:SetMode(mode, _, name, xml)
		if not xml then
			return
		end
		if xml:find("Quebrada", 1, true) then
			launch:ShowErrMsg("^1build quebrada: %s", name)
			return
		end
		build.buildName = name
		build.spec.curClassName = xml:match('className="([^"]*)"') or ""
		build.spec.curAscendClassName = xml:match('ascendClassName="([^"]*)"') or "None"
		build.characterLevel = tonumber(xml:match('level="(%d+)"')) or 1
		base = tonumber(xml:match('<PlayerStat stat="Life" value="(%d+)"')) or 1000
		build.skillsTab.socketGroupList = grupos(xml)
		build.mainSocketGroup = tonumber(xml:match('mainSocketGroup="(%d+)"')) or 1
		build.calcsTab.mainOutput = saida(0)
	end
end

-- Como o do PoB2: o aviso fica em `promptMsg` até alguém fechar.
function launch:ShowErrMsg(fmt, ...)
	if not self.promptMsg then
		self.promptMsg = "^1Error:\n\n^0" .. string.format(fmt, ...) .. "\n^0Press Enter/Escape to dismiss."
	end
end

-- Um quadro: com a marca `buildFlag`, a build é recalculada (contado em RECALCULOS).
RECALCULOS = 0
function launch:OnFrame()
	if build.buildFlag then
		build.buildFlag = false
		RECALCULOS = RECALCULOS + 1
		build.calcsTab.mainOutput = saida(0)
	end
end
