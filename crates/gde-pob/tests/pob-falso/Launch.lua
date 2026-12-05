-- PoB2 de mentira para os testes do gde-pob. Imita só o que a ponte do Guia usa (a classe Item pelo `new`, o modo BUILD
-- com a calcsTab e a itemsTab, o aviso de erro do launch) e, ao subir, tenta o que a cerca do motor tem de recusar.

local launch = {}
SetMainObject(launch)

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

local function vida(texto)
	return tonumber(texto:match("%+(%d+) to maximum Life")) or 0
end

-- A classe Item do PoB2: só o que a ponte olha.
local CLASSES = { Helmets = "Helmet", Rings = "Ring", ["One Hand Maces"] = "Weapon", ["Life Flasks"] = "Flask" }
function new(class, raw)
	assert(class == "Item", "só a classe Item")
	local linhas = {}
	for linha in raw:gmatch("[^\n]+") do
		linhas[#linhas + 1] = linha
	end
	local slot = CLASSES[raw:match("Item Class: ([^\n]+)") or ""]
	local item = {
		rarity = (raw:match("Rarity: (%a+)") or ""):upper(),
		name = linhas[3],
		baseName = linhas[4],
		vida = vida(raw),
		slot = slot,
		travar = raw:find("TRAVAR", 1, true) ~= nil,
		erro = raw:find("ERRO NA CONTA", 1, true) ~= nil,
	}
	if slot then
		item.base = { flask = (slot == "Flask") or nil }
	end
	return item
end

-- O modo BUILD: a vida vem da build, e cada item muda a vida e o DPS dos lacaios pela diferença de vida dele.
local build = { calcsTab = {}, itemsTab = {}, spec = {} }
local base = 1000
local function saida(delta)
	return {
		Life = base + delta,
		EnergyShield = 0,
		Mana = 100,
		TotalEHP = (base + delta) * 2,
		FireResist = 75,
		CombinedDPS = 0,
		Armour = 0 / 0,
		Evasion = math.huge,
		Estranho = 1,
		Minion = { CombinedDPS = 5000 + delta },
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
		return saida((novo and novo.vida or 0) - (velho and velho.vida or 0))
	end, saida(0)
end

local function visivel()
	return true
end
build.itemsTab.activeItemSet = { useSecondWeaponSet = false }
build.itemsTab.slots = {
	Helmet = { slotName = "Helmet", selItemId = 1, shown = visivel },
	["Ring 1"] = { slotName = "Ring 1", selItemId = 0, shown = visivel },
	["Ring 2"] = { slotName = "Ring 2", selItemId = 0, shown = visivel },
	["Ring 3"] = { slotName = "Ring 3", selItemId = 0, shown = function() return false end },
	["Weapon 1"] = { slotName = "Weapon 1", selItemId = 0, weaponSet = 1, shown = visivel },
	["Weapon 1 Swap"] = { slotName = "Weapon 1 Swap", selItemId = 0, weaponSet = 2, shown = visivel },
}
build.itemsTab.items = { [1] = { name = "Elmo Velho", vida = 50 } }
function build.itemsTab:UpdateSockets() end
function build.itemsTab:IsItemValidForSlot(item, slotName)
	return item.slot ~= nil and slotName:sub(1, #item.slot) == item.slot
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
		build.calcsTab.mainOutput = saida(0)
	end
end

-- Como o do PoB2: o aviso fica em `promptMsg` até alguém fechar.
function launch:ShowErrMsg(fmt, ...)
	if not self.promptMsg then
		self.promptMsg = "^1Error:\n\n^0" .. string.format(fmt, ...) .. "\n^0Press Enter/Escape to dismiss."
	end
end

function launch:OnFrame() end
