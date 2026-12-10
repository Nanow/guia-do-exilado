-- O `dkjson` do PoB2 de mentira: só o `encode`, que a busca do Guia usa com o PoB2 0.24.0 ou mais novo. Como o de
-- verdade, a tabela vazia vira lista e o número que não é finito vira `null`; as chaves saem em ordem.

local function texto(s)
	return '"' .. s:gsub('[%c"\\]', function(c)
		if c == '"' or c == "\\" then
			return "\\" .. c
		end
		return string.format("\\u%04x", c:byte())
	end) .. '"'
end

local function encode(v)
	local tipo = type(v)
	if tipo == "table" then
		if next(v) == nil or #v > 0 then
			local partes = {}
			for i = 1, #v do
				partes[i] = encode(v[i])
			end
			return "[" .. table.concat(partes, ",") .. "]"
		end
		local chaves = {}
		for k in pairs(v) do
			chaves[#chaves + 1] = k
		end
		table.sort(chaves, function(a, b)
			return tostring(a) < tostring(b)
		end)
		local partes = {}
		for i, k in ipairs(chaves) do
			partes[i] = texto(tostring(k)) .. ":" .. encode(v[k])
		end
		return "{" .. table.concat(partes, ",") .. "}"
	elseif tipo == "string" then
		return texto(v)
	elseif tipo == "number" then
		if v ~= v or v == math.huge or v == -math.huge then
			return "null"
		end
		return string.format("%.17g", v)
	elseif tipo == "boolean" then
		return tostring(v)
	end
	return "null"
end

return { encode = encode }
