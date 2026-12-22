time = 0
last_log = 0
quality_set = false
aa_set = false

engine.log("DeliraEngine demo start")
engine.set_gravity({x = 0, y = -9.81, z = 0})
engine.set_camera({yaw = 0.8, pitch = 0.35, distance = 14, target = {x = 0, y = 1.5, z = 0}})

local ground = engine.spawn_body({
    shape = "box",
    half_extents = {x = 20, y = 0.5, z = 20},
    position = {x = 0, y = -0.5, z = 0},
    static = true,
    friction = 0.9,
})

for i = 0, 4 do
    engine.spawn_body({
        shape = "box",
        half_extents = {x = 0.5, y = 0.5, z = 0.5},
        position = {x = 0, y = 0.5 + i * 1.05, z = 0},
        friction = 0.9,
    })
end

for i = 1, 6 do
    engine.spawn_body({
        shape = "ball",
        radius = 0.4 + 0.05 * i,
        position = {x = -4 + i * 1.4, y = 4 + i * 0.8, z = 2},
        restitution = 0.6,
        friction = 0.5,
    })
end

local anchor = engine.spawn_body({
    shape = "ball",
    radius = 0.2,
    position = {x = 4, y = 6, z = -2},
    static = true,
})
local bob = engine.spawn_body({
    shape = "ball",
    radius = 0.5,
    position = {x = 6, y = 6, z = -2},
})
engine.spawn_joint({
    type = "spherical",
    body1 = anchor,
    body2 = bob,
    anchor1 = {x = 0, y = 0, z = 0},
    anchor2 = {x = -2, y = 0, z = 0},
})

local base = engine.spawn_body({
    shape = "box",
    half_extents = {x = 0.4, y = 0.4, z = 0.4},
    position = {x = -5, y = 5, z = -3},
    friction = 0.8,
})
local attached = engine.spawn_body({
    shape = "box",
    half_extents = {x = 0.3, y = 0.3, z = 0.3},
    position = {x = -3.5, y = 5, z = -3},
    friction = 0.8,
})
engine.spawn_joint({
    type = "fixed",
    body1 = base,
    body2 = attached,
    anchor1 = {x = 0, y = 0, z = 0},
    anchor2 = {x = -1.5, y = 0, z = 0},
})

local ragdoll = engine.spawn_ragdoll({x = 3, y = 0, z = 0})
local ragdoll_active = false

local wave = {
    name = "wave",
    duration = 2.0,
    tracks = {
        {
            part = "upperarm_r",
            keys = {
                {time = 0.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 2.2})},
                {time = 1.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 1.6})},
                {time = 2.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 2.2})},
            },
        },
        {
            part = "forearm_r",
            keys = {
                {time = 0.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 0.4})},
                {time = 1.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 0.9})},
                {time = 2.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 0.4})},
            },
        },
    },
}
engine.play_animation(ragdoll, wave)

engine.log(" bodies: " .. engine.body_count())

function tick(dt)
    time = time + dt
    engine.set_camera({
        yaw = 0.8 + time * 0.15,
        pitch = 0.35,
        distance = 14,
        target = {x = 0, y = 1.5, z = 0},
    })
    if not quality_set and time > 1 then
        quality_set = true
        engine.set_shadow_quality("high")
        engine.log("shadow quality: high")
    end
    if not aa_set and time > 2 then
        aa_set = true
        engine.set_antialiasing("msaa8")
        engine.log("antialiasing: msaa8")
    end
    if not ragdoll_active and time > 3 then
        ragdoll_active = true
        engine.set_ragdoll_active(ragdoll, true)
        engine.log("ragdoll activated")
    end
    if time - last_log > 3 then
        last_log = time
        local p = engine.get_position(bob)
        engine.log(string.format("pendulum bob: y=%.2f x=%.2f", p.y, p.x))
    end
end
