-- A busca de upgrades do Guia do Exilado: os pesos que o gerador de busca do próprio PoB2 (`Classes/TradeQueryGenerator.lua`)
-- calcula para um slot da build, pilotado sem tela. Roda depois do `hospede.lua` e da `ponte.lua`.
--
-- No PoB2, o botão "Find best" da janela de trade abre as opções (`RequestQuery`) e o "Execute" chama `StartQuery(slot,
-- options)`: ele monta o item de teste, abre um aviso "Please Wait" e cria uma corrotina (`ExecuteQuery`) que mede cada
-- modificador do site no slot; o `OnFrame` do gerador roda a corrotina aos poucos e, no fim, `FinishQuery` ordena os
-- pesos, monta o JSON da busca e o entrega a uma função de volta. Aqui as opções vêm do app, a corrotina roda até o fim
-- (sem tela, o `GetTime` do hospedeiro é sempre 0 e ela nem pausa), a função de volta guarda o JSON, e a lista inteira de
-- pesos é copiada antes do `FinishQuery` (até a 0.23.1, ele a cortava em 35). O aviso só existe na memória, e o próprio
-- `FinishQuery` o fecha (ou este arquivo, se a conta parar no meio). O código do PoB2 não muda.
--
-- Nada de rede: sem o `Data/QueryMods.lua`, o gerador baixaria a lista de modificadores do site de trade e gravaria dois
-- arquivos na pasta do PoB2. Aqui ele nem é criado (e, de todo jeito, o `lcurl` não existe no hospedeiro e a cerca recusa
-- gravar). A busca no site é do app.
--
-- O item copiado, quando vem, entra no slot só na memória (a ideia é a da PR #2 do `upstream`, no `trader_bridge.lua`):
-- vai para a lista de itens da build, é escolhido no slot e a build é recalculada (o gerador parte da saída calculada);
-- no fim, mesmo com erro no meio, tudo volta: o slot ao item de antes, o item sai da lista, a build é recalculada. O
-- `.xml` nunca é gravado.
--
-- Vem da `ponte.lua`: `gde_main`, `gde_take_prompt`, `gde_new` e `gde_weapon_set`.

local generator -- criado na primeira busca: o `InitMods` dele lê o `Data/QueryMods.lua` (uns 700 KB)
local tradeTexts -- o id de cada modificador do site → o texto dele, de todo o QueryMods

-- Até a 0.25.0, o PoB2 devolve "weapon.flail", "Life Flask" e "Mana Flask" como categoria do item (`getTradeCategory`
-- de `Classes/TradeHelpers.lua`), mas as faixas do QueryMods estão em "Flail", "LifeFlask" e "ManaFlask": sem o apelido,
-- o gerador não acharia modificador nenhum para mangual e frascos. A 0.26.0 corrigiu os três nomes, e com ela o apelido
-- fica sem uso. Ele só existe na memória.
local CATEGORY_ALIASES = { ["weapon.flail"] = "Flail", ["Life Flask"] = "LifeFlask", ["Mana Flask"] = "ManaFlask" }

-- A 0.28.0 e a 0.28.1 do PoB2 dividiram o escudo em quatro tipos e dão ao Targe a categoria do foco no site de trade
-- (`getTradeCategory` devolve "armour.focus", "Targe"): a busca iria para os focos. A do site é "armour.targe". A troca
-- só vale para esse par, fica na memória e deixa de ter uso quando o PoB2 corrigir.
local SITE_CATEGORY_FIXES = { Targe = { wrong = "armour.focus", right = "armour.targe" } }

local function finite(v)
	return type(v) == "number" and v == v and v ~= math.huge and v ~= -math.huge
end

local function prepare(made)
	tradeTexts = {}
	for _, mods in pairs(made.modData) do
		if type(mods) == "table" then
			for _, entry in pairs(mods) do
				if type(entry) == "table" then
					for alias, real in pairs(CATEGORY_ALIASES) do
						if entry[real] ~= nil and entry[alias] == nil then
							entry[alias] = entry[real]
						end
					end
					local mod = entry.tradeMod
					if type(mod) == "table" and mod.id then
						tradeTexts[mod.id] = mod.text
					end
				end
			end
		end
	end
end

-- O gerador do PoB2, com a build de agora. `nil, código, mensagem` se não der.
local function getGenerator(itemsTab)
	if not generator then
		local probe = io.open("Data/QueryMods.lua", "r")
		if not probe then
			return nil, "QUERY_MODS_MISSING", "o PoB2 não tem o Data/QueryMods.lua"
		end
		probe:close()
		local ok, made = pcall(gde_new, "TradeQueryGenerator", { itemsTab = itemsTab })
		if not ok then
			return nil, "CALC_FAILED", tostring(made)
		end
		if type(made) ~= "table" or type(made.modData) ~= "table" then
			return nil, "QUERY_MODS_MISSING", "o gerador do PoB2 não leu o Data/QueryMods.lua"
		end
		prepare(made)
		generator = made
	end
	-- A build pode ter sido recarregada desde a última busca: a lista de itens é outra.
	generator.queryTab = { itemsTab = itemsTab }
	generator.itemsTab = itemsTab
	return generator
end

-- As contas pedidas (`{ stat, weight }`), com o rótulo e a transformação da `data.powerStatList` do PoB2; as que ele não
-- conhece ficam de fora. Sem nenhuma, as de fábrica dele (`initStatSortSelectionList` de `Classes/TradeQuery.lua`).
local function statWeights(raw)
	local list = {}
	for _, entry in ipairs(raw or {}) do
		local weight = tonumber(entry.weight)
		if finite(weight) and weight > 0 then
			for _, def in ipairs(data.powerStatList) do
				if def.stat and def.stat == entry.stat and not def.ignoreForItems then
					list[#list + 1] = { stat = def.stat, label = def.label, transform = def.transform, weightMult = weight }
					break
				end
			end
		end
	end
	if #list == 0 then
		list = {
			{ stat = "FullDPS", label = "Full DPS", weightMult = 1.0 },
			{ stat = "TotalEHP", label = "Effective Hit Pool", weightMult = 0.5 },
		}
	end
	return list
end

-- Recalcula a build como o PoB2 faz depois de trocar um item: a marca `buildFlag` e um quadro.
local function recalc(b)
	for _ = 1, 4 do
		b.buildFlag = true
		runCallback("OnFrame")
		if not b.buildFlag then
			return
		end
	end
end

-- A ordem do `FinishQuery`: o maior ganho primeiro; no empate, o maior peso.
local function byGain(a, c)
	if a.meanStatDiff == c.meanStatDiff then
		return math.abs(a.weight) > math.abs(c.weight)
	end
	return a.meanStatDiff > c.meanStatDiff
end

-- A Força, a Destreza e a Inteligência da build com o item do slot e com o slot vazio, e o maior requisito dos itens e das
-- gemas em cada caso (`Int` e `ReqInt` da saída do PoB2): o app tira daí quanto do atributo o item novo precisa dar para a
-- build continuar atendendo os requisitos que o item de hoje garante. O slot vazio é o `repSlotName` sem `repItem` da
-- calculadora do PoB2 (`Modules/CalcSetup.lua`), só na conta: a build não muda. `nil` se a conta não sair.
local function slotAttributes(b, slot)
	-- Sem o Full DPS (o `false`), como a comparação da `ponte.lua`: aqui só os atributos importam.
	local ok, now, empty = pcall(function()
		local calcFunc, base = b.calcsTab:GetMiscCalculator()
		return base, calcFunc({ repSlotName = slot.slotName }, false)
	end)
	if not ok or type(empty) ~= "table" or type(now) ~= "table" then
		return nil
	end
	local list = {}
	for _, attr in ipairs({ "Str", "Dex", "Int" }) do
		local values = { now[attr], now["Req" .. attr], empty[attr], empty["Req" .. attr] }
		for i = 1, 4 do
			if not finite(values[i]) then
				values[i] = 0
			end
		end
		list[#list + 1] = {
			attr = attr,
			have = values[1],
			need = values[2],
			have_without = values[3],
			need_without = values[4],
		}
	end
	return list
end

-- O gerador no slot, com o item que estiver nele. Devolve a tabela da resposta ou `nil, código, mensagem`.
local function runQuery(gen, slot, weights, opts)
	local current = gen.itemsTab.items[slot.selItemId]
	local options = {
		statWeights = weights,
		includeCorrupted = opts.include_corrupted ~= false,
		includeRunes = opts.include_runes == true,
		-- Sem o filtro de espelhados no JSON: a busca que vai ao site é montada pelo app.
		includeMirrored = true,
	}
	if slot.slotName:find("Jewel") then
		-- Joia de raio tem outra lista de modificadores (a regra da PR: base "Time-Lost" ou a linha "Radius:").
		local radius = current ~= nil
			and ((current.baseName or ""):find("Time-Lost", 1, true) ~= nil or current.jewelRadiusLabel ~= nil)
		options.jewelType = radius and "Radius" or "Base"
	end

	local query
	gen.tradeTypeIndex = 1 -- "securable", o de fábrica do PoB2
	gen.calcContext = {}
	gen.requesterContext = {}
	gen.requesterCallback = function(_, made)
		-- Até a 0.23.1 vinha o JSON pronto (`{"query": ..., "sort": ...}`); da 0.24.0 em diante vem a tabela da busca, sem o
		-- envelope `query`. O app lê o mesmo JSON nos dois casos (com o `dkjson` do próprio PoB2).
		if type(made) == "table" then
			made = require("dkjson").encode({ query = made })
		end
		query = made
	end
	gen:StartQuery(slot, options)
	local context = gen.calcContext
	if not context.co then
		return nil, "SLOT_UNSUPPORTED", "o PoB2 não monta busca para o slot " .. slot.slotName
	end
	-- Antes do `FinishQuery`, que põe a categoria no JSON da busca.
	local fix = SITE_CATEGORY_FIXES[context.itemCategory]
	if fix and context.itemCategoryQueryStr == fix.wrong then
		context.itemCategoryQueryStr = fix.right
	end
	while coroutine.status(context.co) ~= "dead" do
		local ok, err = coroutine.resume(context.co, gen)
		if not ok then
			error(err, 0)
		end
	end
	context.co = nil

	-- A lista inteira: o `FinishQuery` da 0.23.1 deixava só as 35 que cabiam na busca dele.
	local all = {}
	for _, w in ipairs(gen.modWeights or {}) do
		if finite(w.weight) and finite(w.meanStatDiff) then
			all[#all + 1] = w
		end
	end
	gen:FinishQuery()
	table.sort(all, byGain)

	local mods = {}
	for _, w in ipairs(all) do
		mods[#mods + 1] = { id = w.tradeModId, text = tradeTexts[w.tradeModId] or "", weight = w.weight, gain = w.meanStatDiff }
	end
	local stats = {}
	for _, w in ipairs(weights) do
		stats[#stats + 1] = { stat = w.stat, weight = w.weightMult }
	end
	return {
		slot = slot.slotName,
		category = context.itemCategoryQueryStr,
		pob_category = context.itemCategory,
		item = current and { name = current.name or "", base = current.baseName or "", rarity = current.rarity or "" } or nil,
		stats = stats,
		mods = mods,
		query = query,
	}
end

-- As mãos do conjunto de armas das contas, como a comparação (`gde_evaluate`) as escolhe (`gde_weapon_set`): no segundo
-- conjunto, `Weapon 1` vira `Weapon 1 Swap`, e no terceiro (0.25.0 do PoB2), `Weapon 1 Set 3`. O resto passa igual. Com o
-- conjunto escolhido pelo jogador na busca, o `gde_use_weapon_set` já o abriu antes da conta.
local function inUse(b, slotName)
	if slotName == "Weapon 1" or slotName == "Weapon 2" then
		return slotName .. (gde_weapon_set_suffix[gde_weapon_set(b)] or "")
	end
	return slotName
end

-- A outra mão do mesmo conjunto (`nil` fora das armas).
local function otherHand(slotName)
	local hand, swap = slotName:match("^Weapon ([12])(.*)$")
	if not hand then
		return nil
	end
	return "Weapon " .. (hand == "1" and "2" or "1") .. swap
end

-- A mão para o item copiado: a outra, se ele cabe lá e não cabe na pedida, ou se cabe nas duas e só a outra tem um item
-- do mesmo tipo; senão, a pedida. Um cetro copiado vai para a mão do cetro, a varinha que só cabe na mão principal volta
-- para ela, e com o mesmo tipo nas duas mãos (duas maças) fica a pedida.
local function handFor(tab, item, slotName)
	local other = otherHand(slotName)
	if not other or not tab.slots[other] then
		return slotName
	end
	local function holdsSame(name)
		local held = tab.items[tab.slots[name].selItemId or 0]
		return held ~= nil and item.type ~= nil and held.type == item.type
	end
	local fitsHere = tab:IsItemValidForSlot(item, slotName)
	local fitsThere = tab:IsItemValidForSlot(item, other)
	if fitsThere and (not fitsHere or (holdsSame(other) and not holdsSame(slotName))) then
		return other
	end
	return slotName
end

-- Os pesos da busca de upgrades para o slot (`Helmet`, `Ring 1`, `Weapon 1`, `Jewel 26725`). Com `raw` (o texto do Ctrl+C
-- do jogo, em inglês), esse item fica no slot durante a conta. `weights`: `{ { stat, weight } }`; `opts`:
-- `include_corrupted`, `include_runes`. Devolve a tabela da resposta ou `nil, código, mensagem`.
--
-- Arma: a mão do conjunto em uso (`inUse`), e o item copiado pode trocar de mão (`handFor`). A resposta diz o slot
-- de verdade (`Weapon 1 Swap`), que é o que a comparação de cada anúncio devolve. A mão vazia não tem busca
-- (`SLOT_EMPTY`): o PoB2 tiraria a categoria de um item que não existe e faria a conta com uma joia (`Diamond`) no lugar
-- da arma.
function gde_trade_query(slotName, raw, weights, opts)
	local b = gde_main().main.modes["BUILD"]
	local tab = b.itemsTab
	tab:UpdateSockets()
	slotName = inUse(b, slotName)
	local slot = tab.slots[slotName]
	if not slot then
		return nil, "SLOT_INVALID", "o PoB2 não tem o slot " .. tostring(slotName)
	end
	local temp
	if raw then
		local ok, item = pcall(gde_new, "Item", raw)
		if not ok then
			return nil, "ITEM_PARSE_FAILED", tostring(item)
		end
		if type(item) ~= "table" or not item.base then
			return nil, "ITEM_PARSE_FAILED", "o PoB2 não reconheceu a base do item"
		end
		slotName = handFor(tab, item, slotName)
		slot = tab.slots[slotName]
		if not tab:IsItemValidForSlot(item, slotName) then
			return nil, "BASELINE_INVALID", "o item não cabe no slot " .. slotName
		end
		temp = item
	end
	if not temp and otherHand(slotName) and not tab.items[slot.selItemId or 0] then
		return nil, "SLOT_EMPTY", "não há item no slot " .. slotName
	end
	local gen, code, message = getGenerator(tab)
	if not gen then
		return nil, code, message
	end

	gde_take_prompt()
	local popups = #main.popups
	local previous = slot.selItemId or 0
	local ok, result, failCode, failMessage = pcall(function()
		if temp then
			tab:AddItem(temp, true)
			slot:SetSelItemId(temp.id)
			tab:PopulateSlots()
			recalc(b)
			local msg = gde_take_prompt()
			if msg then
				error(msg, 0)
			end
		end
		local made, code, message = runQuery(gen, slot, statWeights(weights), opts or {})
		if made then
			-- Com o item copiado ainda no slot: ele é o "item de hoje" da conta.
			made.attributes = slotAttributes(b, slot)
		end
		return made, code, message
	end)
	-- O aviso "Please Wait" fica aberto quando a conta para no meio.
	while #main.popups > popups do
		main:ClosePopup()
	end
	if temp then
		local undone, err = pcall(function()
			slot:SetSelItemId(previous)
			if temp.id then
				tab.items[temp.id] = nil
				for i = #tab.itemOrderList, 1, -1 do
					if tab.itemOrderList[i] == temp.id then
						table.remove(tab.itemOrderList, i)
						break
					end
				end
			end
			tab:PopulateSlots()
			recalc(b)
		end)
		if not undone then
			ok, result = false, "o item temporário não saiu do slot: " .. tostring(err)
		end
	end
	local prompt = gde_take_prompt()
	if not ok then
		return nil, "CALC_FAILED", tostring(result)
	end
	if not result then
		return nil, failCode, failMessage
	end
	if prompt then
		return nil, "CALC_FAILED", prompt
	end
	result.temporary = temp ~= nil
	return result
end
