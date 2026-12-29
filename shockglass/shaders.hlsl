// Minimal bridge to the GPUI vertex transform and sprite sampler.
SamplerState s_sprite : register(s0);
cbuffer View : register(b0) { float2 viewport; float2 view_pad; };
float4 to_device_position_impl(float2 p) {
    return float4(p.x * 2.0 / viewport.x - 1.0, 1.0 - p.y * 2.0 / viewport.y, 0, 1);
}
