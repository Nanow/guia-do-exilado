-- O hospedeiro do PoB2 dentro do Guia do Exilado: as funções que o programa do PoB2 daria ao Lua (janela, desenho,
-- arquivos), sem desenhar nada, e a cerca de arquivos. Roda antes da `Launch.lua` do PoB2 instalado.
--
-- As funções sem tela são uma cópia adaptada do `HeadlessWrapper.lua` do Path of Building Community (PoE2), sob a licença
-- MIT:
--
--   Copyright (c) 2016 David Gowor
--
--   Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
--   documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
--   rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
--   persons to whom the Software is furnished to do so, subject to the following conditions:
--
--   The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
--   Software.
--
--   THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
--   WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
--   COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
--   OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
--
-- O que muda em relação ao original: a cerca (abaixo), o `lua-utf8` mínimo, o `require` do `lcurl` desligado como lá, e o
-- fim: em vez de esperar uma tecla quando o PoB2 para ao subir, devolve o erro ao Rust.
--
-- Vem do Rust: `loadfile` (com a cerca e sem a linha "#@" do começo dos arquivos do PoB2, que o LuaJIT novo não aceita),
-- `gde_allow` (a decisão da cerca), `gde_log` (o registro, que vai para o stderr: o stdout é a conversa com o app) e
-- `GDE_PACKAGE_PATH`.

-- ── a cerca ──
-- Toda abertura de arquivo passa pelo `gde_allow`: só a pasta do PoB2, nunca a `userdata/` nem o `Settings.xml`, e nada de
-- gravar. Caminho relativo é da pasta do PoB2 (o processo não muda de pasta).
local rawOpen = io.open
function io.open(path, mode)
	local real, err = gde_allow(tostring(path), mode)
	if not real then
		return nil, err
	end
	return rawOpen(real, mode or "r")
end

function io.lines(path, ...)
	if path == nil then
		error("io.lines sem arquivo: desligado pelo Guia", 2)
	end
	local file, err = io.open(path, "r")
	if not file then
		error(err, 2)
	end
	local formats = { ... }
	return function()
		local line = file:read(unpack(formats))
		if line == nil then
			file:close()
		end
		return line
	end
end

local function refused(name)
	return function(path)
		gde_allow(tostring(path or name), "w")
		return nil, "Permission denied"
	end
end
os.remove = refused("os.remove")
os.rename = refused("os.rename")
os.tmpname = nil
os.execute = function() return nil end
os.exit = function() error("os.exit desligado pelo Guia", 2) end
io.popen = nil
io.tmpfile = nil
io.input = function() error("io.input desligado pelo Guia", 2) end
io.output = function() error("io.output desligado pelo Guia", 2) end
-- O stdin e o stdout são a conversa com o app: o Lua não lê nem escreve neles.
io.read = function() return nil end
io.stdin = nil
io.stdout = io.stderr

local function joined(sep, ...)
	local parts = {}
	for i = 1, select("#", ...) do
		parts[i] = tostring((select(i, ...)))
	end
	return table.concat(parts, sep)
end
function print(...)
	gde_log(joined("\t", ...))
end
function io.write(...)
	gde_log(joined("", ...))
	return io.stderr
end

function dofile(path)
	return assert(loadfile(path))()
end

arg = {} -- a Main.lua do PoB2 olha arg[1] (a build a abrir)
package.path = GDE_PACKAGE_PATH
package.cpath = ""

-- O buscador de arquivos do `require` do LuaJIT abre o arquivo em C, por fora da cerca. Este faz o mesmo caminho pelo
-- `io.open` e pelo `loadfile` daqui. (Os buscadores de módulo em C o modo seguro do `mlua` já desligou.)
package.loaders[2] = function(name)
	local file = (name:gsub("%.", "/"))
	local tried = {}
	for template in package.path:gmatch("[^;]+") do
		local path = (template:gsub("%?", function()
			return file
		end))
		local handle = io.open(path, "r")
		if handle then
			handle:close()
			local chunk, err = loadfile(path)
			if not chunk then
				error(("error loading module '%s' from file '%s':\n\t%s"):format(name, path, tostring(err)), 2)
			end
			return chunk
		end
		tried[#tried + 1] = "\n\tno file '" .. path .. "'"
	end
	return table.concat(tried)
end

-- O `lua-utf8` é um módulo em C que nem toda instalação traz (o Flatpak do Rusty PoB não traz). Sem tela, o PoB2 só usa o
-- `reverse` (o separador de milhar, `Modules/Common.lua`); o resto vem do `string`.
package.preload["lua-utf8"] = function()
	local u = {}
	for k, v in pairs(string) do
		u[k] = v
	end
	u.reverse = function(s)
		local t = {}
		for ch in s:gmatch("[%z\1-\127\194-\244][\128-\191]*") do
			table.insert(t, 1, ch)
		end
		return table.concat(t)
	end
	return u
end

-- ── daqui em diante, o HeadlessWrapper.lua do PoB2 ──

-- Callbacks
local callbackTable = {}
local mainObject
function runCallback(name, ...)
	if callbackTable[name] then
		return callbackTable[name](...)
	elseif mainObject and mainObject[name] then
		return mainObject[name](mainObject, ...)
	end
end
function SetCallback(name, func)
	callbackTable[name] = func
end
function GetCallback(name)
	return callbackTable[name]
end
function SetMainObject(obj)
	mainObject = obj
end

-- Image Handles
local imageHandleClass = {}
imageHandleClass.__index = imageHandleClass
function NewImageHandle()
	return setmetatable({}, imageHandleClass)
end
function imageHandleClass:Load(fileName, ...)
	self.valid = true
end
function imageHandleClass:Unload()
	self.valid = false
end
function imageHandleClass:IsValid()
	return self.valid
end
function imageHandleClass:SetLoadingPriority(pri) end
function imageHandleClass:ImageSize()
	return 1, 1
end

-- Rendering
function RenderInit(flag, ...) end
function GetScreenSize()
	return 1920, 1080
end
function GetScreenScale()
	return 1
end
function GetVirtualScreenSize()
	return GetScreenSize()
end
function GetDPIScaleOverridePercent()
	return 1
end
function SetDPIScaleOverridePercent(scale) end
function SetClearColor(r, g, b, a) end
function SetDrawLayer(layer, subLayer) end
function SetViewport(x, y, width, height) end
function SetDrawColor(r, g, b, a) end
function GetDrawColor(r, g, b, a) end
function DrawImage(imgHandle, left, top, width, height, tcLeft, tcTop, tcRight, tcBottom) end
function DrawImageQuad(imageHandle, x1, y1, x2, y2, x3, y3, x4, y4, s1, t1, s2, t2, s3, t3, s4, t4) end
function DrawString(left, top, align, height, font, text) end
function DrawStringWidth(height, font, text)
	return 1
end
function DrawStringCursorIndex(height, font, text, cursorX, cursorY)
	return 0
end
function StripEscapes(text)
	return text:gsub("%^%d", ""):gsub("%^x%x%x%x%x%x%x", "")
end
function GetAsyncCount()
	return 0
end

-- Search Handles
function NewFileSearch() end

-- General Functions
function SetWindowTitle(title) end
function GetCursorPos()
	return 0, 0
end
function SetCursorPos(x, y) end
function ShowCursor(doShow) end
function IsKeyDown(keyName) end
function Copy(text) end
function Paste() end
function Deflate(data)
	return ""
end
function Inflate(data)
	return ""
end
function GetTime()
	return 0
end
function GetScriptPath()
	return ""
end
function GetRuntimePath()
	return ""
end
function GetUserPath()
	return ""
end
function MakeDir(path) end
function RemoveDir(path) end
function SetWorkDir(path) end
function GetWorkDir()
	return ""
end
function LaunchSubScript(scriptText, funcList, subList, ...) end
function AbortSubScript(ssID) end
function IsSubScriptRunning(ssID) end
function LoadModule(fileName, ...)
	if not fileName:match("%.lua") then
		fileName = fileName .. ".lua"
	end
	local func, err = loadfile(fileName)
	if func then
		return func(...)
	else
		error("LoadModule() error loading '" .. fileName .. "': " .. err)
	end
end
function PLoadModule(fileName, ...)
	if not fileName:match("%.lua") then
		fileName = fileName .. ".lua"
	end
	local func, err = loadfile(fileName)
	if func then
		return PCall(func, ...)
	else
		error("PLoadModule() error loading '" .. fileName .. "': " .. err)
	end
end
function PCall(func, ...)
	local ret = { pcall(func, ...) }
	if ret[1] then
		table.remove(ret, 1)
		return nil, unpack(ret)
	else
		return ret[2]
	end
end
function ConPrintf(fmt, ...)
	gde_log(string.format(fmt, ...))
end
function ConPrintTable(tbl, noRecurse) end
function ConExecute(cmd) end
function ConClear() end
function SpawnProcess(cmdName, args) end
function OpenURL(url) end
function SetProfiling(isEnabled) end
function Restart() end
function Exit() end
function TakeScreenshot() end
function GetCloudProvider(fullPath)
	return nil, nil, nil
end

local l_require = require
function require(name)
	-- Como no original: o lcurl (rede) não é usado sem tela.
	if name == "lcurl.safe" then
		return
	end
	return l_require(name)
end

dofile("Launch.lua")

-- Usa o ModCache do PoB2 (o original o desliga só na CI dele, pela variável CI).
mainObject.continuousIntegrationMode = false

runCallback("OnInit")
runCallback("OnFrame") -- pelo menos um quadro, para tudo se inicializar

if mainObject.promptMsg then
	error("o PoB2 parou ao subir: " .. StripEscapes(tostring(mainObject.promptMsg)), 0)
end

-- O modo BUILD; com uma build carregada, tudo o que importa está nele.
build = mainObject.main.modes["BUILD"]

function gde_main()
	return mainObject
end

function loadBuildFromXML(xmlText, name)
	mainObject.main:SetMode("BUILD", false, name or "", xmlText)
	runCallback("OnFrame")
end
