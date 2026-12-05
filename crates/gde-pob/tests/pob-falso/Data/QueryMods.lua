-- O `Data/QueryMods.lua` de mentira: a lista de modificadores do site de trade que o gerador de busca do PoB2 lê, com as
-- faixas de cada categoria de item. Os ids e os textos são os do site.
return {
	Explicit = {
		["3299347043"] = {
			Helmet = { min = 10, max = 30 },
			Ring = { min = 5, max = 15 },
			["1HMace"] = { min = 20, max = 40 },
			specialCaseData = {},
			tradeMod = { id = "explicit.stat_3299347043", text = "+# to maximum Life", type = "explicit" },
		},
		["4220027924"] = {
			Ring = { min = 6, max = 10 },
			specialCaseData = {},
			tradeMod = { id = "explicit.stat_4220027924", text = "+#% to Cold Resistance", type = "explicit" },
		},
		-- Valor negativo: perde ganho e fica de fora.
		["1050105434"] = {
			Helmet = { min = -5, max = -5 },
			specialCaseData = {},
			tradeMod = { id = "explicit.stat_1050105434", text = "+# to maximum Mana", type = "explicit" },
		},
	},
	Implicit = {},
	Corrupted = {
		["2901986750"] = {
			Helmet = { min = 1, max = 3 },
			specialCaseData = {},
			tradeMod = { id = "enchant.stat_2901986750", text = "+#% to all Elemental Resistances", type = "enchant" },
		},
	},
}
