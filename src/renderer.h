#pragma once
#include "lens.h"
#include "morph_vs.h"
#include "morph_ps.h"

enum class Align {Left,Center,Right};
constexpr auto Left=Align::Left, Center=Align::Center, Right=Align::Right;
struct Surface {
    ComPtr<ID3D11Texture2D> texture;
    ComPtr<ID3D11ShaderResourceView> view;
    ComPtr<ID2D1Bitmap1> bitmap;
};
struct Renderer {
    ComPtr<ID3D11Device> gpu;
    ComPtr<ID3D11DeviceContext> ctx;
    ComPtr<IDXGISwapChain1> swap;
    ComPtr<ID3D11Texture2D> screen;
    ComPtr<ID3D11Texture2D> retainedPage;
    ComPtr<ID3D11RenderTargetView> target;
    ComPtr<ID3D11VertexShader> vs;
    ComPtr<ID3D11PixelShader> ps;
    ComPtr<ID3D11SamplerState> sampler;
    ComPtr<ID3D11Buffer> viewCB,paramsCB;
    ComPtr<ID2D1Factory1> factory;
    ComPtr<ID2D1Device> d2;
    ComPtr<ID2D1DeviceContext> dc;
    ComPtr<ID2D1SolidColorBrush> brush;
    ComPtr<IWICImagingFactory> wic;
    ComPtr<IDWriteFactory5> dwrite;
    ComPtr<IDWriteInMemoryFontFileLoader> memoryLoader;
    ComPtr<IDWriteFontCollection1> font;
    std::unordered_map<unsigned,ComPtr<IDWriteTextFormat>> formats;
    std::map<string,ComPtr<ID2D1Bitmap>> icons;
    ComPtr<ID2D1Bitmap> frame;
    Surface base,over,direct;
    HWND wnd=nullptr;
    unsigned width=0,height=0;
    float dpi=1;
    bool software=false,offscreen=false,light=false,contrast=false;
    Color accent=0xd37918;
    Color color(Color rgb) const {
        int r=(rgb>>16)&255,g=(rgb>>8)&255,b=rgb&255;
        if(max({r,g,b})-min({r,g,b})>8 || rgb==accent)return rgb;
        if(contrast&&!light){if(r<35)return 0x030303;if(r>110)return 0xf3f3f3;}
        if(!light)return rgb;
        int v=r<62?255-int(r*1.1f):r>114?max(25,182-int(.72f*r)):255-r;
        if(contrast&&r>110)v=15;
        return unsigned(v)*0x10101u;
    }
    static constexpr auto format=DXGI_FORMAT_B8G8R8A8_UNORM;
    Box viewport()const{return {0,0,float(width),float(height)};}
    Box area()const{return viewport().scale(1/dpi);}
    ~Renderer(){if (dwrite && memoryLoader) dwrite->UnregisterFontFileLoader(memoryLoader.Get());}
    Renderer()=default;
    Renderer(const Renderer&)=delete;
    Renderer& operator=(const Renderer&)=delete;
    void init(HWND handle,bool headless=false,bool warp=false) {
        wnd=handle;offscreen=headless;
        D3D_FEATURE_LEVEL levels[]{D3D_FEATURE_LEVEL_11_1,D3D_FEATURE_LEVEL_11_0};
        auto create=[&](D3D_DRIVER_TYPE type) {
            return D3D11CreateDevice(nullptr,type,nullptr,D3D11_CREATE_DEVICE_BGRA_SUPPORT,levels,2,D3D11_SDK_VERSION,
                gpu.ReleaseAndGetAddressOf(),nullptr,ctx.ReleaseAndGetAddressOf());
        };
        if (warp||FAILED(create(D3D_DRIVER_TYPE_HARDWARE))) {software=true;check(create(D3D_DRIVER_TYPE_WARP),"WARP");}
        ComPtr<IDXGIDevice1> dev;check(gpu.As(&dev));dev->SetMaximumFrameLatency(1);
        if(!offscreen) {
            ComPtr<IDXGIAdapter> adapter;check(dev->GetAdapter(&adapter));
            ComPtr<IDXGIFactory2> dx;check(adapter->GetParent(IID_PPV_ARGS(&dx)));
            DXGI_SWAP_CHAIN_DESC1 desc{};desc.Width=1;desc.Height=1;desc.Format=format;
            desc.SampleDesc.Count=1;desc.BufferUsage=DXGI_USAGE_RENDER_TARGET_OUTPUT;
            desc.BufferCount=2;desc.SwapEffect=DXGI_SWAP_EFFECT_FLIP_DISCARD;
            desc.Scaling=DXGI_SCALING_STRETCH;desc.AlphaMode=DXGI_ALPHA_MODE_IGNORE;
            check(dx->CreateSwapChainForHwnd(gpu.Get(),wnd,&desc,nullptr,nullptr,&swap),"SwapChain");
            dx->MakeWindowAssociation(wnd,DXGI_MWA_NO_ALT_ENTER);
        }
        check(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED,factory.GetAddressOf()),"Direct2D");
        check(factory->CreateDevice(dev.Get(),&d2));check(d2->CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE,&dc));
        dc->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        check(dc->CreateSolidColorBrush(D2D1::ColorF(0,0,0),&brush));
        check(CoCreateInstance(CLSID_WICImagingFactory,nullptr,CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&wic)),"WIC");
        check(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED,__uuidof(IDWriteFactory5),reinterpret_cast<IUnknown**>(dwrite.GetAddressOf())),"DirectWrite");
        initFonts();initIcons();initShader();
    }
    void initFonts() {
        auto bytes=resource(10);
        check(dwrite->CreateInMemoryFontFileLoader(&memoryLoader));
        check(dwrite->RegisterFontFileLoader(memoryLoader.Get()));
        ComPtr<IDWriteFontFile> file;
        check(memoryLoader->CreateInMemoryFontFileReference(dwrite.Get(),bytes.data(),(UINT)bytes.size(),nullptr,&file),"Inter");
        ComPtr<IDWriteFontSetBuilder1> builder;
        check(dwrite->CreateFontSetBuilder(&builder));check(builder->AddFontFile(file.Get()));
        ComPtr<IDWriteFontSet> set;check(builder->CreateFontSet(&set));
        check(dwrite->CreateFontCollectionFromFontSet(set.Get(),&font));
    }
    ComPtr<ID2D1Bitmap> loadImage(std::span<BYTE> bytes) {
        ComPtr<IWICStream> stream;check(wic->CreateStream(&stream));
        check(stream->InitializeFromMemory(bytes.data(),(DWORD)bytes.size()));
        ComPtr<IWICBitmapDecoder> decoder;
        check(wic->CreateDecoderFromStream(stream.Get(),nullptr,WICDecodeMetadataCacheOnLoad,&decoder));
        ComPtr<IWICBitmapFrameDecode> first;check(decoder->GetFrame(0,&first));
        ComPtr<IWICFormatConverter> convert;check(wic->CreateFormatConverter(&convert));
        check(convert->Initialize(first.Get(),GUID_WICPixelFormat32bppPBGRA,WICBitmapDitherTypeNone,nullptr,0,WICBitmapPaletteTypeCustom));
        ComPtr<ID2D1Bitmap> bmp;
        check(static_cast<ID2D1RenderTarget*>(dc.Get())->CreateBitmapFromWicBitmap(convert.Get(),nullptr,&bmp));
        return bmp;
    }
    void initIcons() {
        const std::pair<const char*,int> list[]={
            #include "resources.inc"
        };
        for(auto [name,id]:list) icons[name]=loadImage(resource(id));
    }
    void initShader() {
        check(gpu->CreateVertexShader(shockVS,sizeof(shockVS),nullptr,&vs),"ShockGlass VS");
        check(gpu->CreatePixelShader(shockPS,sizeof(shockPS),nullptr,&ps),"ShockGlass PS");
        D3D11_SAMPLER_DESC samp{};
        samp.Filter=D3D11_FILTER_MIN_MAG_MIP_LINEAR;samp.AddressU=samp.AddressV=samp.AddressW=D3D11_TEXTURE_ADDRESS_CLAMP;
        samp.MaxLOD=D3D11_FLOAT32_MAX;samp.ComparisonFunc=D3D11_COMPARISON_NEVER;
        check(gpu->CreateSamplerState(&samp,&sampler));
        D3D11_BUFFER_DESC b{};b.ByteWidth=16;b.BindFlags=D3D11_BIND_CONSTANT_BUFFER;
        check(gpu->CreateBuffer(&b,nullptr,&viewCB));
        b.ByteWidth=sizeof(glass::Morph);check(gpu->CreateBuffer(&b,nullptr,&paramsCB));
    }
    D3D11_TEXTURE2D_DESC desc() const {
        D3D11_TEXTURE2D_DESC d{};d.Width=width;d.Height=height;d.Format=format;
        d.MipLevels=1;d.ArraySize=1;d.SampleDesc.Count=1;
        d.BindFlags=D3D11_BIND_RENDER_TARGET|D3D11_BIND_SHADER_RESOURCE;
        return d;
    }
    void makeSurface(Surface &s) {
        auto d=desc();check(gpu->CreateTexture2D(&d,nullptr,&s.texture));
        check(gpu->CreateShaderResourceView(s.texture.Get(),nullptr,&s.view));
        ComPtr<IDXGISurface> surface;check(s.texture.As(&surface));
        auto props=D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET,D2D1::PixelFormat(format,D2D1_ALPHA_MODE_IGNORE),96,96);
        check(dc->CreateBitmapFromDxgiSurface(surface.Get(),&props,&s.bitmap),"D2D bitmap");
    }
    void resize(unsigned w,unsigned h,float scale) {
        dpi=scale;if(!w||!h||(w==width&&h==height)) return;
        dc->SetTarget(nullptr);ctx->ClearState();
        direct={};screen.Reset();target.Reset();retainedPage.Reset();base={};over={};
        width=w;height=h;
        if(offscreen) {auto d=desc();check(gpu->CreateTexture2D(&d,nullptr,&screen));}
        else {
            check(swap->ResizeBuffers(0,width,height,DXGI_FORMAT_UNKNOWN,0),"ResizeBuffers");
            check(swap->GetBuffer(0,IID_PPV_ARGS(&screen)));
        }
        check(gpu->CreateRenderTargetView(screen.Get(),nullptr,&target));
        ComPtr<IDXGISurface> surface;check(screen.As(&surface));
        auto props=D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_TARGET|D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            D2D1::PixelFormat(format,D2D1_ALPHA_MODE_IGNORE),96,96);
        check(dc->CreateBitmapFromDxgiSurface(surface.Get(),&props,&direct.bitmap),"Back buffer");
        const float dimensions[]{float(width),float(height),0,0};
        ctx->UpdateSubresource(viewCB.Get(),0,nullptr,dimensions,0,0);
    }
    void ensureLayers() {
        if(!base.texture)makeSurface(base);
        if(!over.texture)makeSurface(over);
    }
    void begin(Surface& s) {
        dc->SetTarget(s.bitmap.Get());dc->BeginDraw();dc->SetTransform(D2D1::Matrix3x2F::Scale(dpi,dpi));
    }
    void end() {
        auto h=dc->EndDraw();dc->SetTarget(nullptr);check(h,"EndDraw");
    }
    void overlay(){ctx->CopyResource(over.texture.Get(),base.texture.Get());begin(over);}
    void rememberPage(bool fromBase=false) {
        if(!over.texture)return;
        if(!retainedPage){auto d=desc();check(gpu->CreateTexture2D(&d,nullptr,&retainedPage));}
        ctx->CopyResource(retainedPage.Get(),fromBase?base.texture.Get():over.texture.Get());
    }
    void restorePage(Box areaToRestore) {
        if(!retainedPage)return;
        auto b=viewport().intersect(areaToRestore.scale(dpi));if(!b.valid())return;
        D3D11_BOX src{(UINT)b.x,(UINT)b.y,0,(UINT)std::ceil(b.r()),(UINT)std::ceil(b.b()),1};
        src.right=min(src.right,width);src.bottom=min(src.bottom,height);
        ctx->CopySubresourceRegion(base.texture.Get(),0,src.left,src.top,0,retainedPage.Get(),0,&src);
    }
    void compose(bool hasOverlay,const glass::Morph *m=nullptr,float fade=1.f) {
        if (hasOverlay && !m && fade<1) {
            begin(base);
            dc->DrawBitmap(over.bitmap.Get(),area().rect(),sat(fade),D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,nullptr);
            end();hasOverlay=false;
        }
        ctx->CopyResource(screen.Get(),hasOverlay&&!m?over.texture.Get():base.texture.Get());
        if (!m) return;
        ctx->UpdateSubresource(paramsCB.Get(),0,nullptr,m,0,0);
        D3D11_VIEWPORT v{0,0,float(width),float(height),0,1};
        ctx->RSSetViewports(1,&v);ctx->OMSetRenderTargets(1,target.GetAddressOf(),nullptr);
        ctx->IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        ctx->IASetInputLayout(nullptr);ctx->VSSetShader(vs.Get(),nullptr,0);ctx->PSSetShader(ps.Get(),nullptr,0);
        ctx->VSSetConstantBuffers(0,1,viewCB.GetAddressOf());
        ctx->VSSetConstantBuffers(2,1,paramsCB.GetAddressOf());
        ctx->PSSetConstantBuffers(2,1,paramsCB.GetAddressOf());
        ID3D11ShaderResourceView* images[]={base.view.Get(),over.view.Get()};
        ctx->PSSetShaderResources(6,2,images);ctx->PSSetSamplers(0,1,sampler.GetAddressOf());
        ctx->Draw(4,0);
        ID3D11ShaderResourceView* none[]={nullptr,nullptr};
        ctx->PSSetShaderResources(6,2,none);ctx->OMSetRenderTargets(0,nullptr,nullptr);
    }
    void present() { if(swap)check(swap->Present(1,0),"Present"); }
    void upload(unsigned w,unsigned h,unsigned pitch,const BYTE* data) {
        if(!frame||frame->GetPixelSize().width!=w||frame->GetPixelSize().height!=h){
            frame.Reset();auto props=D2D1::BitmapProperties(D2D1::PixelFormat(format,D2D1_ALPHA_MODE_IGNORE));
            check(static_cast<ID2D1RenderTarget*>(dc.Get())->CreateBitmap({w,h},nullptr,0,props,&frame));
        }
        check(frame->CopyFromMemory(nullptr,data,pitch),"Video frame");
    }
    // Readback of this application's own render target only, used by the regression suite.
    vector<BYTE> readback() {
        auto d=desc();d.Usage=D3D11_USAGE_STAGING;d.BindFlags=0;d.CPUAccessFlags=D3D11_CPU_ACCESS_READ;
        ComPtr<ID3D11Texture2D> copy;check(gpu->CreateTexture2D(&d,nullptr,&copy));
        ctx->CopyResource(copy.Get(),screen.Get());D3D11_MAPPED_SUBRESOURCE map{};
        vector<BYTE> data(size_t(width)*height*4);
        check(ctx->Map(copy.Get(),0,D3D11_MAP_READ,0,&map));
        for(unsigned y=0;y<height;y++) {
            BYTE* row=data.data()+size_t(y)*width*4;
            memcpy(row,static_cast<BYTE*>(map.pData)+size_t(y)*map.RowPitch,size_t(width)*4);
            for(unsigned x=0;x<width;x++) row[x*4+3]=255;
        }
        ctx->Unmap(copy.Get(),0);return data;
    }
    void png(const fs::path& out) {
        auto data=readback();encodePng(out,data,width,height);
    }
    void framePng(const fs::path& out){
        if(!frame)throw std::runtime_error("Brak obrazu");
        auto size=frame->GetPixelSize();
        ComPtr<ID2D1Bitmap1> copy;
        auto props=D2D1::BitmapProperties1(D2D1_BITMAP_OPTIONS_CPU_READ|D2D1_BITMAP_OPTIONS_CANNOT_DRAW,D2D1::PixelFormat(format,D2D1_ALPHA_MODE_IGNORE),96,96);
        check(dc->CreateBitmap(size,nullptr,0,&props,&copy));
        check(copy->CopyFromBitmap(nullptr,frame.Get(),nullptr));
        vector<BYTE> data(size_t(size.width)*size.height*4);
        D2D1_MAPPED_RECT mapped{};
        check(copy->Map(D2D1_MAP_OPTIONS_READ,&mapped));
        for(unsigned y=0;y<size.height;++y){
            BYTE* row=data.data()+size_t(y)*size.width*4;
            memcpy(row,mapped.bits+size_t(y)*mapped.pitch,size_t(size.width)*4);
            for(unsigned x=0;x<size.width;x++)row[x*4+3]=255;
        }
        check(copy->Unmap());
        encodePng(out,data,size.width,size.height);
    }
    void encodePng(const fs::path& out,vector<BYTE>& data,UINT w,UINT h) {
        ComPtr<IWICStream> stream;
        check(wic->CreateStream(&stream));check(stream->InitializeFromFilename(out.c_str(),GENERIC_WRITE),"PNG file");
        ComPtr<IWICBitmapEncoder> enc;check(wic->CreateEncoder(GUID_ContainerFormatPng,nullptr,&enc));
        check(enc->Initialize(stream.Get(),WICBitmapEncoderNoCache));ComPtr<IWICBitmapFrameEncode> f;
        check(enc->CreateNewFrame(&f,nullptr));check(f->Initialize(nullptr));check(f->SetSize(w,h));
        auto pf=GUID_WICPixelFormat32bppBGRA;check(f->SetPixelFormat(&pf));
        if(pf!=GUID_WICPixelFormat32bppBGRA) throw std::runtime_error("PNG format");
        check(f->WritePixels(h,w*4,(UINT)data.size(),data.data()));check(f->Commit());check(enc->Commit());
    }
    ID2D1SolidColorBrush* ink(Color rgb,float alpha=1) {
        brush->SetColor(D2D1::ColorF(color(rgb),sat(alpha)));return brush.Get();
    }
    void clear(Color c){dc->Clear(D2D1::ColorF(color(c)));}
    void raw(Box b,Color c,float radius=0,float a=1) {
        brush->SetColor(D2D1::ColorF(c,sat(a)));dc->FillRoundedRectangle({b.rect(),radius,radius},brush.Get());
    }
    void clip(Box b) {dc->PushAxisAlignedClip(b.rect(),D2D1_ANTIALIAS_MODE_ALIASED);}
    void unclip(){dc->PopAxisAlignedClip();}
    void fill(Box b,Color c,float radius=0,float a=1) {
        if(!b.valid()||a<=0) return;
        if(radius>0) dc->FillRoundedRectangle({b.rect(),radius,radius},ink(c,a));
        else dc->FillRectangle(b.rect(),ink(c,a));
    }
    void stroke(Box b,Color c,float radius=0,float a=1,float widthPx=1) {
        b=b.pad(widthPx*.5f);
        if(!b.valid()||a<=0) return;
        dc->DrawRoundedRectangle({b.rect(),radius,radius},ink(c,a),widthPx);
    }
    void line(float x,float y,float x2,float y2,Color c,float widthPx=1,float a=1) {
        dc->DrawLine({x,y},{x2,y2},ink(c,a),widthPx);
    }
    void dot(float x,float y,float r,Color c,float a=1) {if(r>0)dc->FillEllipse({{x,y},r,r},ink(c,a));}
    void ring(float x,float y,float r,Color c,float weight=1,float a=1) {if(r>0)dc->DrawEllipse({{x,y},r,r},ink(c,a),weight);}
    void poly(std::initializer_list<Point> points,Color color,float a=1) {
        if(points.size()<3)return;
        ComPtr<ID2D1PathGeometry> path;check(factory->CreatePathGeometry(&path));ComPtr<ID2D1GeometrySink> sink;
        check(path->Open(&sink));auto p=points.begin();sink->BeginFigure({p->x,p->y},D2D1_FIGURE_BEGIN_FILLED);
        for(++p;p!=points.end();++p)sink->AddLine({p->x,p->y});
        sink->EndFigure(D2D1_FIGURE_END_CLOSED);check(sink->Close());dc->FillGeometry(path.Get(),ink(color,a));
    }
    void gradient(Box b,Color top,Color bottom,float r=0,float a=1,float a2=-1) {
        if(!b.valid())return;
        D2D1_GRADIENT_STOP stops[]={{0,D2D1::ColorF(top,sat(a))},{1,D2D1::ColorF(bottom,sat(a2<0?a:a2))}};
        ComPtr<ID2D1GradientStopCollection> sc;
        check(static_cast<ID2D1RenderTarget*>(dc.Get())->CreateGradientStopCollection(stops,2,&sc));
        ComPtr<ID2D1LinearGradientBrush> g;check(dc->CreateLinearGradientBrush({{b.x,b.y},{b.x,b.b()}},sc.Get(),&g));
        dc->FillRoundedRectangle({b.rect(),r,r},g.Get());
    }
    void shadow(Box b,float rad=10,float amount=1) {
        for(int i=14;i>0;--i) {
            float d=float(i)*1.28f;raw(b.pad(-d).move(0,d*.42f+2),0x000000,rad+d,amount*.058f*(1-i/15.f)*(light?.55f:1.f));
        }
    }
    void image(ID2D1Bitmap* img,Box b,float alpha=1) {
        if(img&&b.valid()) dc->DrawBitmap(img,b.rect(),sat(alpha),D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,nullptr);
    }
    void icon(const string& key,Box b,float alpha=1,float zoom=1,Color tint=0) {
        auto it=icons.find(key);if(it==icons.end()) return;
        auto& bm=it->second;auto s=bm->GetPixelSize();
        Box rc=b.center(s.width*zoom,s.height*zoom);
        rc.x=std::round(rc.x*dpi)/dpi;rc.y=std::round(rc.y*dpi)/dpi;
        if(tint||(light&&key!="title-logo"&&key!="play"&&key!="pause"&&!key.starts_with("volume"))){
            dc->SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            dc->FillOpacityMask(bm.Get(),ink(tint?tint:0xd9d9d9,alpha),rc.rect(),nullptr);
            dc->SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }else image(bm.Get(),rc,alpha);
    }
    ComPtr<ID2D1Bitmap> bitmap(unsigned w,unsigned h,const BYTE* data) {
        ComPtr<ID2D1Bitmap> bm;auto props=D2D1::BitmapProperties(D2D1::PixelFormat(format,D2D1_ALPHA_MODE_IGNORE));
        check(static_cast<ID2D1RenderTarget*>(dc.Get())->CreateBitmap({w,h},data,w*4,props,&bm));
        return bm;
    }
    IDWriteTextFormat* style(float size,int weight=400,bool symbol=false) {
        unsigned key=(unsigned)std::round(size*10)*4096+unsigned(weight)+(symbol?2048:0);
        auto &f=formats[key];if(f) return f.Get();
        check(dwrite->CreateTextFormat(symbol?L"Segoe Fluent Icons":L"Inter",symbol?nullptr:font.Get(),
            (DWRITE_FONT_WEIGHT)weight,DWRITE_FONT_STYLE_NORMAL,DWRITE_FONT_STRETCH_NORMAL,size,L"en-US",&f),"Font");
        f->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        f->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        if(!symbol) {
            DWRITE_TRIMMING tr{DWRITE_TRIMMING_GRANULARITY_CHARACTER,0,0};
            ComPtr<IDWriteInlineObject> ellipsis;
            if(SUCCEEDED(dwrite->CreateEllipsisTrimmingSign(f.Get(),&ellipsis))) f->SetTrimming(&tr,ellipsis.Get());
        }
        return f.Get();
    }
    // Cache immutable DirectWrite layouts. Position, color and opacity change
    // during transitions without changing line breaks or glyph placement.
    struct Label {
        wstring value;
        IDWriteTextFormat* format=nullptr;
        float w=0,h=0,advance=-1;
        Align align=Left;
        uint64_t used=0;
        ComPtr<IDWriteTextLayout> layout;
    };
    std::array<std::array<Label,4>,128> labels;
    Label scratch;
    uint64_t drawId=0;
    Label& label(wstring_view s,IDWriteTextFormat* f,float w,float h,Align align) {
        auto slot=&scratch;
        if(s.size()<=512){
            auto& bucket=labels[std::hash<wstring_view>{}(s)%labels.size()];
            slot=&bucket[0];
            for(auto& row:bucket){
                if(row.format==f&&row.align==align&&row.w==w&&row.h==h&&row.value==s){
                    row.used=++drawId;return row;
                }
                if(row.used<slot->used)slot=&row;
            }
        }
        ComPtr<IDWriteTextLayout> result;
        check(dwrite->CreateTextLayout(s.data(),(UINT)s.size(),f,w,h,&result),"Text layout");
        if(align!=Left)check(result->SetTextAlignment(align==Center?DWRITE_TEXT_ALIGNMENT_CENTER:DWRITE_TEXT_ALIGNMENT_TRAILING));
        if(slot!=&scratch)slot->value=s;
        slot->format=f;slot->align=align;slot->w=w;slot->h=h;slot->advance=-1;
        slot->layout=std::move(result);slot->used=++drawId;return *slot;
    }
    float measure(wstring_view s,float size=14,int weight=400) {
        if(s.empty())return 0;
        auto& row=label(s,style(size,weight),65535,100,Left);
        if(row.advance<0){
            DWRITE_TEXT_METRICS metrics{};
            check(row.layout->GetMetrics(&metrics));
            row.advance=metrics.widthIncludingTrailingWhitespace;
        }
        return row.advance;
    }
    void text(wstring_view s,Box b,float size=14,Color c=0xe6e6e6,Align align=Left,int weight=400,float alpha=1,bool symbol=false) {
        if(!b.valid()||s.empty()||alpha<=0)return;
        auto& row=label(s,style(size,weight,symbol),b.w,b.h,align);
        dc->DrawTextLayout({b.x,b.y},row.layout.Get(),ink(c,alpha),D2D1_DRAW_TEXT_OPTIONS_CLIP);
    }
    void glyph(wchar_t code,Box b,float size=16,Color c=0xd9d9d9,float alpha=1) {
        text(wstring_view(&code,1),b,size,c,Center,400,alpha,true);
    }
    void checkmark(Box b,Color c,float a=1) {
        line(b.cx()-5.4f,b.cy(),b.cx()-1.6f,b.cy()+4,c,1.7f,a);
        line(b.cx()-1.6f,b.cy()+4,b.cx()+6,b.cy()-4,c,1.7f,a);
    }
};
