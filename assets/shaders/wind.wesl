// The wind, and the shadows of the clouds that it carries. The values are those of `clouds.rs`, a test compares them.

/// Where it blows to, x and z.
const WIND: vec2<f32> = vec2(0.94, 0.34117);
/// Metres per second.
const SPEED: f32 = 12.0;
/// Edge of the field of clouds, which repeats.
const FIELD: f32 = 43200.0;
/// How far a point of a cloud and its shadow are apart, x and z, for each metre of height. Follows from the direction of the sun.
const SLANT: vec2<f32> = vec2(1.285714, -0.732143);

/// Metres along the wind and across it.
fn into_wind(p: vec2<f32>) -> vec2<f32> {
    return vec2(dot(p, WIND), p.y * WIND.x - p.x * WIND.y);
}

/// Where to look in the texture with the shadows of the clouds, for a place in the world. The texture belongs to the
/// height of the sea, so from higher up we go on along the sunlight until we are there.
fn below_clouds(p: vec3<f32>, time: f32) -> vec2<f32> {
    return (into_wind(p.xz + SLANT * p.y) - vec2(SPEED * time, 0.0)) / FIELD;
}
