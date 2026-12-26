struct Params
{
    int index;
    column_major float2x2 transform;
};

[[vk::push_constant]] ConstantBuffer<Params> params;

[shader("vertex")]
float4 vertexMain() : SV_Position
{
    return float4(params.transform[params.index], 0.0, 1.0);
}

[shader("fragment")]
float4 fragmentMain() : SV_Target0
{
    return 1.0;
}
