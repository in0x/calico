struct Vertex
{
    float3 position;
    float2 uv;
};

struct Draw
{
    Vertex* vertices;
    float4x4 transform;
};

[[vk::push_constant]] ConstantBuffer<Draw> draw;

struct VertexOutput
{
    float4 position : SV_Position;
    float2 uv : TEXCOORD0;
};

[shader("vertex")]
VertexOutput vertexMain(uint index : SV_VertexID)
{
    Vertex vertex = draw.vertices[index];
    VertexOutput output;
    output.position = mul(draw.transform, float4(vertex.position, 1.0));
    output.uv = vertex.uv;
    return output;
}

[shader("fragment")]
float4 fragmentMain(VertexOutput input) : SV_Target0
{
    return float4(input.uv, 0.0, 1.0);
}
