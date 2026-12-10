-- A ponte do Guia do Exilado com o PoB2 já de pé (o `hospede.lua` rodou antes): carregar uma build e comparar um item.
--
-- A comparação é a mesma conta do tooltip do PoB2 (`Classes/ItemsTab.lua`, `AddItemTooltip`): os slots ativos onde o item
-- cabe e, em cada um, `calcFunc({ repSlotName = slot, repItem = item })` contra a saída da build como está. Nada é gravado:
-- o item só existe na memória, durante a conta.
--
-- Vem do Rust: `GDE_STATS` (as chaves da saída do PoB2 que voltam, do personagem e dos lacaios).

local function finite(v)
	return type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge
end

-- Os números de uma saída do PoB2 que o Guia usa.
local function pick(output)
	local stats = { player = {}, minion = {} }
	if type(output) ~= "table" then
		return stats
	end
	for _, key in ipairs(GDE_STATS.player) do
		if finite(output[key]) then
			stats.player[key] = output[key]
		end
	end
	if type(output.Minion) == "table" then
		for _, key in ipairs(GDE_STATS.minion) do
			if finite(output.Minion[key]) then
				stats.minion[key] = output.Minion[key]
			end
		end
	end
	return stats
end

-- O aviso que o PoB2 abriu (erro ao ler a build, erro numa conta), já fechado. `nil` sem aviso.
local function takePrompt()
	local main = gde_main()
	local msg = main.promptMsg
	if not msg then
		return nil
	end
	main.promptMsg, main.promptCol, main.promptFunc = nil, nil, nil
	return (StripEscapes(tostring(msg)):gsub("\n+Press Enter/Escape.*$", ""))
end
-- A busca (`busca.lua`) também fecha os avisos.
gde_take_prompt = takePrompt

local function currentBuild()
	return gde_main().main.modes["BUILD"]
end

-- Um objeto de uma classe do PoB2. O jeito de criar mudou na 0.24.0: até a 0.23.1, `new("Item", raw)` chamava o
-- construtor (guardado em `_constructor`); da 0.24.0 em diante, o construtor é o método com o nome da classe, chamado à
-- parte (`new("Item"):Item(raw)`), e o `new` recusa argumento a mais. Decidido uma vez, pelas classes já carregadas
-- (quando a ponte cria o primeiro objeto, o PoB2 já subiu e carregou dezenas delas).
local argsInNew
function gde_new(className, ...)
	if argsInNew == nil then
		argsInNew = false
		local classes = type(common) == "table" and common.classes or {}
		for _, class in pairs(classes) do
			if type(class) == "table" and rawget(class, "_constructor") ~= nil then
				argsInNew = true
				break
			end
		end
	end
	if argsInNew then
		return new(className, ...)
	end
	local object = new(className)
	return object[className](object, ...)
end

-- O conjunto de armas das contas (1 ou 2). Da 0.24.0 em diante, o PoB2 calcula com o conjunto da habilidade principal
-- (`mainEnv.weaponSet`), e o tooltip compara nas mãos desse conjunto; até a 0.23.1, com o conjunto mostrado na aba Items.
function gde_weapon_set(b)
	local env = b.calcsTab and b.calcsTab.mainEnv
	if env and env.weaponSet then
		return env.weaponSet
	end
	return (b.itemsTab.activeItemSet and b.itemsTab.activeItemSet.useSecondWeaponSet) and 2 or 1
end

-- Carrega a build. Devolve `true` ou `nil, mensagem`.
function gde_load_build(xmlText, name)
	takePrompt()
	if GlobalCache and GlobalCache.cachedData then
		wipeGlobalCache()
	end
	loadBuildFromXML(xmlText, name)
	local msg = takePrompt()
	if msg then
		return nil, msg
	end
	build = currentBuild()
	if not (build and build.calcsTab and build.calcsTab.mainOutput and build.itemsTab) then
		return nil, "o PoB2 não montou a build"
	end
	return true
end

-- A classe, a ascendência, o nível e os números da build carregada.
function gde_summary()
	local b = currentBuild()
	local spec = b.spec or {}
	return {
		class = spec.curClassName or "",
		ascendancy = spec.curAscendClassName or "",
		level = b.characterLevel or 0,
		stats = pick(b.calcsTab.mainOutput),
	}
end

-- Quantas linhas de modificador o PoB2 não reconheceu: as que ele guarda com `extra` (o texto que sobrou da leitura) e
-- que o tooltip dele mostra em vermelho. Ficam fora da conta.
local function unread(item)
	local n = 0
	for _, list in ipairs({ item.enchantModLines, item.runeModLines, item.implicitModLines, item.explicitModLines }) do
		for _, modLine in ipairs(list or {}) do
			if modLine.extra then
				n = n + 1
			end
		end
	end
	return n
end

-- Compara um item (o texto do Ctrl+C do jogo, em inglês). Devolve a tabela da comparação ou `nil, código, mensagem`.
function gde_evaluate(raw)
	local b = currentBuild()
	local ok, item = pcall(gde_new, "Item", raw)
	if not ok then
		return nil, "ITEM_PARSE_FAILED", tostring(item)
	end
	if type(item) ~= "table" or not item.base then
		return nil, "ITEM_PARSE_FAILED", "o PoB2 não reconheceu a base do item"
	end
	if item.base.flask then
		-- O tooltip compara frascos e talismãs pelo efeito ativo, não pela troca no slot.
		return nil, "ITEM_UNSUPPORTED", "frasco ou talismã"
	end

	local tab = b.itemsTab
	tab:UpdateSockets()
	local weaponSet = gde_weapon_set(b)
	local slots = {}
	for slotName, slot in pairs(tab.slots) do
		-- A mão do conjunto das contas entra mesmo escondida na aba Items (o conjunto da habilidade principal pode não ser o
		-- mostrado), como no tooltip da 0.24.0; na 0.23.1 as duas regras dão o mesmo.
		if tab:IsItemValidForSlot(item, slotName) and not slot.inactive
			and (not slot.weaponSet or slot.weaponSet == weaponSet) and (slot.weaponSet or slot.shown()) then
			slots[#slots + 1] = slot
		end
	end
	-- O `pairs` não tem ordem: a do nome deixa a resposta igual a cada vez (Ring 1 antes de Ring 2).
	table.sort(slots, function(a, c) return a.slotName < c.slotName end)

	local calcFunc, calcBase = b.calcsTab:GetMiscCalculator()
	local out = {
		item = { name = item.name or "", base = item.baseName or "", rarity = item.rarity or "", unread = unread(item) },
		before = pick(calcBase),
		slots = {},
	}
	for _, slot in ipairs(slots) do
		local selItem = tab.items[slot.selItemId]
		local output = calcFunc({ repSlotName = slot.slotName, repItem = item })
		out.slots[#out.slots + 1] = {
			slot = slot.slotName,
			replacing = selItem and selItem.name or nil,
			after = pick(output),
		}
	end
	local msg = takePrompt()
	if msg then
		return nil, "CALC_FAILED", msg
	end
	return out
end
