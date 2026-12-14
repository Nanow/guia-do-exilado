-- A ponte do Guia do Exilado com o PoB2 já de pé (o `hospede.lua` rodou antes): carregar uma build e comparar um item.
--
-- A comparação é a mesma conta do tooltip do PoB2 (`Classes/ItemsTab.lua`, `AddItemTooltip`): os slots ativos onde o item
-- cabe e, em cada um, `calcFunc({ repSlotName = slot, repItem = item }, false)` contra a saída da build como está (o
-- `false` deixa de fora o Full DPS, que a comparação não lê; veja `gde_evaluate`). Nada é gravado: o item só existe na
-- memória, durante a conta.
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

-- O conjunto de armas das contas (1 ou 2; da 0.25.0 em diante, também o 3). Da 0.24.0 em diante, o PoB2 calcula com o
-- conjunto da habilidade principal (`mainEnv.weaponSet`), e o tooltip compara nas mãos desse conjunto; até a 0.23.1, com
-- o conjunto mostrado na aba Items (`useSecondWeaponSet`; na 0.25.0 o conjunto de itens guarda o número, `weaponSet`).
function gde_weapon_set(b)
	local env = b.calcsTab and b.calcsTab.mainEnv
	if env and env.weaponSet then
		return env.weaponSet
	end
	local set = b.itemsTab.activeItemSet
	if set and tonumber(set.weaponSet) then
		return tonumber(set.weaponSet)
	end
	return (set and set.useSecondWeaponSet) and 2 or 1
end

-- O sufixo do nome das mãos de cada conjunto de armas, como o PoB2 os chama (`Weapon 1`, `Weapon 1 Swap` e, da 0.25.0
-- em diante, `Weapon 1 Set 3`).
gde_weapon_set_suffix = { "", " Swap", " Set 3" }

-- O conjunto de armas aberto na aba Items: o número (`weaponSet`, da 0.25.0 em diante) ou a marca do segundo.
local function shownSet(set)
	return tonumber(set.weaponSet) or (set.useSecondWeaponSet and 2 or 1)
end

-- O grupo de gemas principal e o conjunto de armas que a build trouxe, para voltar a eles.
local savedMain, savedSet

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
	savedMain = build.mainSocketGroup
	savedSet = shownSet(build.itemsTab.activeItemSet or {})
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

-- Recalcula a build como o PoB2 faz depois de uma troca: a marca `buildFlag` e um quadro, até ela baixar.
local function recalc(b)
	for _ = 1, 4 do
		b.buildFlag = true
		runCallback("OnFrame")
		if not b.buildFlag then
			return
		end
	end
end

-- O grupo pode ser o principal: ligado, no conjunto de armas que a build monta e com uma habilidade.
local function usable(group)
	local skills = group.displaySkillList
	return group.enabled and group.slotEnabled ~= false and skills ~= nil and skills[group.mainActiveSkill or 1] ~= nil
end

-- Troca o grupo de gemas principal só na memória e recalcula; `nil` volta ao que a build trouxe, e também o grupo que a
-- build não tem ou que não pode ser o principal. Devolve o número em uso.
function gde_main_skill(index)
	local b = currentBuild()
	local list = b.skillsTab and b.skillsTab.socketGroupList or {}
	local want = index
	if not (want and list[want] and usable(list[want])) then
		want = savedMain
	end
	if want and b.mainSocketGroup ~= want then
		b.mainSocketGroup = want
		recalc(b)
	end
	return b.mainSocketGroup
end

-- Abre o outro conjunto de armas (1, 2 ou 3) só na memória, como os botões I e II da aba Items do PoB2, e recalcula; `nil`
-- volta ao que a build trouxe. Devolve `true`, ou `nil, código, mensagem` quando as contas continuam em outro conjunto: a
-- habilidade principal não usa o pedido, e a arma dele não mudaria número nenhum. Aí nada fica trocado.
function gde_use_weapon_set(want)
	local b = currentBuild()
	local set = b.itemsTab.activeItemSet
	if not set then
		return nil, "CALC_FAILED", "a build não tem conjunto de itens"
	end
	local function show(number)
		if shownSet(set) == number then
			return
		end
		if set.weaponSet ~= nil then
			set.weaponSet = number
		else
			set.useSecondWeaponSet = number == 2
		end
		recalc(b)
	end
	show(want or savedSet or 1)
	if want and gde_weapon_set(b) ~= want then
		show(savedSet or 1)
		return nil, "WEAPON_SET_UNUSED", "a habilidade principal não usa o conjunto de armas " .. want
	end
	return true
end

-- As habilidades da build: para cada grupo de gemas, o nome da habilidade e os números com ele como principal (o PoB2
-- recalcula uma vez por grupo). No fim volta ao principal, mesmo se uma conta quebrar.
function gde_skills()
	local b = currentBuild()
	local list = b.skillsTab and b.skillsTab.socketGroupList or {}
	local original = b.mainSocketGroup
	local out = {}
	local ok, err = pcall(function()
		for index, group in ipairs(list) do
			local skill = group.displaySkillList and group.displaySkillList[group.mainActiveSkill or 1]
			local effect = skill and skill.activeEffect
			local granted = effect and effect.grantedEffect
			local row = { index = index, name = granted and granted.name or "" }
			if usable(group) then
				b.mainSocketGroup = index
				recalc(b)
				row.stats = pick(b.calcsTab.mainOutput)
			end
			out[#out + 1] = row
		end
	end)
	b.mainSocketGroup = original
	recalc(b)
	if not ok then
		error(err, 0)
	end
	return out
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

-- Compara um item (o texto do Ctrl+C do jogo, em inglês). Devolve a tabela da comparação ou `nil, código, mensagem`. Com
-- `only` (o nome de um slot, `Ring 1`), só nesse slot: a busca de upgrades quer cada anúncio no slot da busca, e não em
-- todos onde ele cabe (os dois anéis, as joias da árvore).
function gde_evaluate(raw, only)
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
		if (not only or slotName == only) and tab:IsItemValidForSlot(item, slotName) and not slot.inactive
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
	-- Sem o Full DPS: o PoB2 o refaz em cada conta (uma build inteira por habilidade marcada para ele) quando não se pede
	-- `false` ou quando a aba da árvore está à vista (`Modules/Calcs.lua`, `getMiscCalculator`), e a comparação só lê o DPS
	-- da habilidade principal (`CombinedDPS`). Numa build com 4 habilidades no Full DPS, a conta de cada slot caiu de 20 a
	-- 49 ms para 7 a 12 ms, com os mesmos números (medido em 11/12/2026, `docs/OTIMIZACAO.md`). A aba volta mesmo se a
	-- conta der erro: é ela que o próximo quadro desenha.
	local view = b.viewMode
	b.viewMode = "ITEMS"
	local done, err = pcall(function()
		for _, slot in ipairs(slots) do
			local selItem = tab.items[slot.selItemId]
			local output = calcFunc({ repSlotName = slot.slotName, repItem = item }, false)
			out.slots[#out.slots + 1] = {
				slot = slot.slotName,
				replacing = selItem and selItem.name or nil,
				after = pick(output),
			}
		end
	end)
	b.viewMode = view
	if not done then
		error(err, 0)
	end
	local msg = takePrompt()
	if msg then
		return nil, "CALC_FAILED", msg
	end
	return out
end
