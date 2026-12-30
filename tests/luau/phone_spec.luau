-- real_garages_phone.luau with a stand-in for VISE and the title: the tile, the pictures, the messages and the way back.
local bad, count = {}, 0
local function test(name, f)
	count += 1
	local ok, why = xpcall(f, function(e) return tostring(e) .. "\n" .. debug.traceback() end)
	if not ok then table.insert(bad, "FAILED " .. name .. ": " .. why) end
end
local function eq(a, b, what)
	if a ~= b then error(string.format("%s: %s, not %s", what, tostring(a), tostring(b)), 2) end
end

-- A fresh world with the script loaded.
local function world()
	local W = { now = 100, out = true, screen = 5, tiles = {}, presses = {}, host = {}, sent = {}, drawn = {}, freed = {}, log = {},
		handlers = {}, removed = 0, steps = {}, pictures = {}, notices = {}, add_err = nil, add_calls = 0, load_calls = 0 }
	local vise = { events = {}, time = { clock = function() return W.now end }, gameui = { phone = {} }, native = {} }
	function vise.log(s) table.insert(W.log, s) end
	function vise.joaat(s) return "joaat " .. s end
	function vise.on_tick(f) W.tick_fn = f end
	function vise.on_unload(f) W.unload_fn = f end
	function vise.events.on(name, f) W.handlers[name] = f end
	function vise.events.emit(name, v)
		if name == "rgvi_phone.to_host" then table.insert(W.host, v) else table.insert(W.sent, { name = name, v = v }) end
	end
	function vise.gameui.picture_load(path, name) W.load_calls += 1 W.pictures[name] = path return "0xICON" end
	function vise.gameui.picture_release() return true end
	function vise.gameui.notice(...) table.insert(W.notices, { ... }) return 1 end
	local phone = vise.gameui.phone
	function phone.app_add(name, label, icon)
		W.add_calls += 1
		if W.add_err then return nil, W.add_err end
		table.insert(W.tiles, { name = name, label = label, icon = icon })
		return #W.tiles
	end
	function phone.app_poll(tile) local n = W.presses[tile] or 0 W.presses[tile] = 0 return n end
	function phone.app_remove() W.removed += 1 end
	function phone.is_open() return W.out end
	function phone.overlay_set(_, on) W.covered = on end
	local natives = {
		["PLAYER::PLAYER_PED_ID"] = function() return "me" end,
		["MOBILE::_GET_MOBILE_PHONE_MODEL_FOR_PED"] = function() return 77 end,
		["ENTITY::_GET_ENTITY_ATTACHED_TO_PED_RIGHT_HAND"] = function() return "handset" end,
		["ENTITY::GET_ENTITY_MODEL"] = function() return 77 end,
		["HUD::_GET_ENTITY_RENDER_TARGET_ID"] = function() return W.screen end,
		["GRAPHICS::_UPDATE_RENDER_TARGET_ON_ENTITY"] = function(_, _, id) W.screen = id return 1 end,
		["GRAPHICS::_ALLOCATE_RENDER_TARGET"] = function() return 9 end,
		["GRAPHICS::_DEALLOCATE_RENDER_TARGET"] = function(id) table.insert(W.freed, id) end,
		["HUD::GET_DEFAULT_SCRIPT_RENDERTARGET_RENDER_ID"] = function() return 1 end,
		["HUD::SET_TEXT_RENDER_ID"] = function() end,
		["PAD::DISABLE_CONTROL_ACTION"] = function() end,
	}
	function vise.native.available() return true end
	function vise.native.handle_valid(h) return h ~= nil end
	function vise.native.call(name, _, ...) return natives[name](...) end
	local libs = {
		ui_kit_draw = { width = function() return 690 end, height = function() return 1206 end, begin_frame = function() end,
			end_frame = function() end, set_screen = function() end, backend = function() return "game" end,
			image = function(p, _, _, _, _, _, uv)
				table.insert(W.drawn, p.name .. " " .. p.key)
				W.columns, W.rows = uv[3], uv[4]
			end, rect = function() table.insert(W.drawn, "blank") end },
		real_garages_buttons = { new = function() return { reset = function() end,
			step = function() local s = W.steps W.steps = {} return s end } end },
		real_garages_input = { reader = function() return function() return false end end },
	}
	local f = assert(load_file("real_garages_phone.luau"))
	setfenv(f, setmetatable({ vise = vise, require = function(n) return assert(libs[n], n) end }, { __index = getfenv() }))
	f()
	function W.hear(msg) W.handlers["rgvi_phone.host"](msg) end
	function W.run(seconds)
		local till = W.now + (seconds or 0.02)
		while W.now < till do
			W.now += 0.02
			W.tick_fn(0.02)
		end
	end
	-- the messages for the library since the last look
	function W.told()
		local names = {}
		for _, m in W.host do table.insert(names, m.t) end
		local said = W.host
		W.host = {}
		return table.concat(names, " "), said
	end
	function W.open()
		W.hear({ t = "apps", list = { { id = "sunshine", label = "Sunshine", icon = "icon.png" } } })
		W.run()
		W.told()
		W.presses[1] = 1
		W.run()
	end
	return W
end
local function picture(W, seq)
	W.hear({ t = "frame", key = "0x" .. seq, name = "rgvi_frame_" .. seq % 3, w = 690 + 2 * seq, h = 1206 + seq, seq = seq })
end

test("asks for the apps until they come, and adds one tile", function()
	local W = world()
	W.run()
	eq(W.told(), "hello", "at once")
	W.run(11)
	eq(W.told(), "hello", "again")
	W.open()
	W.hear({ t = "apps", list = { { id = "sunshine", label = "Sunshine", icon = "icon.png" } } })
	eq(#W.tiles, 1, "tiles")
	eq(W.tiles[1].icon, "0xICON", "icon")
	W.run(11)
	eq(string.find(W.told(), "hello"), nil, "no more")
end)

test("draws the newest picture of the open app only", function()
	local W = world()
	picture(W, 1)
	W.open()
	eq(W.told(), "open", "opened")
	eq(W.covered, true, "covers the home screen")
	eq(W.drawn[#W.drawn], "blank", "nothing yet")
	picture(W, 4)
	picture(W, 3)
	W.run(0.2)
	eq(W.drawn[#W.drawn], "rgvi_frame_1 0x4", "the newest")
	eq(W.screen, 9, "our screen is on the phone")
	picture(W, 5)
	W.run()
	eq(W.drawn[#W.drawn], "rgvi_frame_2 0x5", "the next")
	eq(W.columns, 690 / 700, "without its spare columns")
	eq(W.rows, 1206 / 1211, "without its spare rows")
end)

test("pictures are given up once the phone has its own screen back", function()
	local W = world()
	W.open()
	picture(W, 1)
	W.run(0.2)
	W.told()
	W.hear({ t = "exit", app = "sunshine" })
	W.run()
	eq(W.told(), "close", "closed")
	eq(W.screen, 5, "the phone's own")
	eq(#W.freed, 0, "ours still lives")
	W.run(0.3)
	eq(W.told(), "", "the title may still draw it")
	W.run(0.4)
	eq(W.freed[1], 9, "freed")
	eq(W.told(), "free", "now they can go")
	W.run(1)
	eq(W.told(), "", "once")
	-- and again
	W.presses[1] = 1
	W.run()
	eq(W.told(), "open", "opened again")
	eq(W.drawn[#W.drawn], "blank", "no old picture")
end)

test("the phone put away closes the app", function()
	local W = world()
	W.open()
	W.told()
	W.out = false
	W.run()
	eq(W.told(), "close", "closed")
	eq(W.covered, false, "covers nothing")
end)

test("buttons and calls go both ways", function()
	local W = world()
	W.open()
	W.told()
	W.steps = { { b = "a" }, { b = "down", r = true } }
	W.run()
	local names, said = W.told()
	eq(names, "pad pad", "buttons")
	eq(said[2].b .. tostring(said[2].r), "downtrue", "a held one")
	W.hear({ t = "call", app = "sunshine", id = 3, fn = "ssr.status", args = {} })
	eq(W.sent[1].name .. " " .. W.sent[1].v.fn, "rgvi_phone.call ssr.status", "asked")
	W.handlers["rgvi_phone.reply"]({ id = 3, ok = true, v = "yes" })
	names, said = W.told()
	eq(names .. said[1].id .. tostring(said[1].ok) .. said[1].v, "reply3trueyes", "answered")
	W.hear({ t = "call", app = "sunshine", id = 4, fn = "ssr.status", args = {} })
	W.run(5.5)
	names, said = W.told()
	eq(names .. said[1].id .. tostring(said[1].ok), "reply4false", "nobody answered")
	W.hear({ t = "call", app = "sunshine", id = 5, fn = "notify", args = { "Registered." } })
	W.run()
	eq(W.notices[1][3], "Registered.", "a notice")
	eq((W.told()), "reply", "told")
end)

test("unloading gives everything back", function()
	local W = world()
	W.open()
	picture(W, 1)
	W.run(0.2)
	W.told()
	W.unload_fn("reload")
	eq(W.told(), "close free", "closed and freed")
	eq(W.screen, 5, "the phone's own screen")
	eq(W.removed, 1, "the tile")
end)

test("not_supported stops asking and tells the main script", function()
	local W = world()
	W.add_err = "phone: not_supported"
	W.run()
	eq(W.told(), "hello", "first hello")
	W.hear({ t = "apps", list = { { id = "sunshine", label = "Sunshine", icon = "icon.png" } } })
	eq(W.add_calls, 1, "tried once")
	eq(W.load_calls, 1, "loaded icon once")
	eq(#W.sent, 1, "told main script")
	eq(W.sent[1].name, "rgvi_phone.refused", "event name")
	eq(W.sent[1].v.why, "phone: not_supported", "why")
	W.run(30)
	eq(W.told(), "", "no more hellos")
	-- a second apps list (e.g. main script reload) re-emits refused without calling app_add or picture_load again
	W.hear({ t = "apps", list = { { id = "sunshine", label = "Sunshine", icon = "icon.png" } } })
	eq(W.add_calls, 1, "still tried once")
	eq(W.load_calls, 1, "still loaded icon once")
	eq(#W.sent, 2, "told again")
end)

test("transient refusal keeps retrying until it works", function()
	local W = world()
	W.add_err = "not_ready"
	W.run()
	eq(W.told(), "hello", "first hello")
	W.hear({ t = "apps", list = { { id = "sunshine", label = "Sunshine", icon = "icon.png" } } })
	eq(W.add_calls, 1, "first try")
	eq(#W.sent, 0, "not permanently refused")
	W.run(11)
	eq(W.told(), "hello", "asks again")
	W.add_err = nil
	W.hear({ t = "apps", list = { { id = "sunshine", label = "Sunshine", icon = "icon.png" } } })
	eq(#W.tiles, 1, "added once ready")
end)

print(string.format("phone_spec: %d of %d pass", count - #bad, count))
if #bad > 0 then error(table.concat(bad, "\n"), 0) end
