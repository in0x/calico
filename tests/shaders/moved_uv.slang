struct Vertex
{
    float3 position;
    float padding;
    float2 uv;
};

struct Draw
{
    Vertex* vertices;
    float4x4 transform;
};

[[vk::push_constant]] ConstantBuffer<Draw> draw;

[shader("vertex")]
float4 vertexMain(uint index : SV_VertexID) : SV_Position
{
    return float4(draw.vertices[index].uv, 0.0, 1.0);
}

[shader("fragment")]
float4 fragmentMain() : SV_Target0
{
    return 1.0;
}
