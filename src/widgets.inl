// Shared hit-testing and paint primitives. Coordinates always use device-independent pixels.
    void push(Box b){
        clips.push_back(clipBox);clipBox=clipBox.intersect(b);graphics().clip(clipBox);
    }
    void pop(){graphics().unclip();clipBox=clips.back();clips.pop_back();}
    bool hit(Key key,Box b,wstring hint={},bool accessible=true) {
        if(disableHits||!key)return false;
        b=b.intersect(clipBox);if(!b.valid())return false;
        hits.push_back({b,key,std::move(hint),accessible});
        return hot==key||focus==key;
    }
    Hit findHit(float x,float y)const{
        for(auto it=hits.rbegin();it!=hits.rend();++it)if(it->b.has(x,y))return *it;
        return {};
    }
    Box findBox(Key key)const{
        for(auto it=hits.rbegin();it!=hits.rend();++it)if(it->key==key)return it->b;
        return {};
    }
    float hover(Key key) {
        if(!key)return 0;
        if(focus==key&&keyboard)return 1;
        if(hot!=key&&lastHot!=key)return 0;
        double time=ms(130);
        float k=time>0?smooth(float((now-hotAt)/time)):1.f;
        if(k<1)animating=true;
        return hot==key?k:1-k;
    }
    void changeHot(Key next){
        if(hot==next)return;
        lastHot=hot;hot=next;hotAt=tipAt=now;invalidate();
        if(next.a!=A::Seek){hoverMs=-1;requestedMs=-1;hoverPicture={};}
    }
    float react(Key key,Box b,wstring hint={},bool activeMark=false,float rad=5) {
        hit(key,b,std::move(hint));float h=hover(key);
        auto& g=graphics();
        if(activeMark)g.fill(b,accent,rad,.12f);
        if(h>0)g.fill(b,0xffffff,rad,.07f*h);
        if(pressed.key==key)g.fill(b,0xffffff,rad,.06f);
        return h;
    }
    void iconButton(Key key,Box b,const string& name,wstring hint,bool activeMark=false,float zoom=1,bool enabled=true) {
        auto& g=graphics();
        float h=enabled?react(key,b,std::move(hint),false):0;
        if(key.a==A::Close)g.fill(b,0xd13645,4,h);
        auto tint=activeMark?accent:h>.01f?blend(0x929292,0xf5f5f5,h):0;
        g.icon(name,b,enabled?1:.34f,zoom*(pressed.key==key?.93f:1.f),tint);
    }
    void glyphButton(Key key,Box b,wchar_t code,wstring hint,float size=16,bool activeMark=false,bool enabled=true) {
        float h=enabled?react(key,b,std::move(hint),false):0;
        graphics().glyph(code,b,size,activeMark?accent:blend(0x999999,0xffffff,h),enabled?1:.32f);
    }
    void button(Key key,Box b,wstring_view label,bool primary=false,bool enabled=true,wchar_t glyph=0,wstring hint={}) {
        auto& g=graphics();
        if(enabled)hit(key,b,std::move(hint));
        float h=enabled?hover(key):0;
        bool down=enabled&&pressed.key==key;
        Color bg=primary?blend(0x151515,accent,.23f+.2f*h):blend(0x1d1d1d,0x383838,h);
        Color fg=primary?blend(accent,0xffffff,.25f):0xe1e1e1;
        if(g.light&&primary){bg=accent;fg=0xf5f5f5;}
        g.fill(b,enabled?bg:0x181818,5);
        if(down)g.fill(b,0xffffff,5,.09f);
        if(primary&&prefs[P::sheen]&&h>0)g.stroke(b,accent,5,.5f*h);
        float left=0;
        if(glyph) {
            left=22;float x=max(b.x+5,b.cx()-(g.measure(label,14)+22)*.5f);
            g.glyph(glyph,{x,b.y,18,b.h},15,fg,enabled?1:.3f);
        }
        g.text(label,{b.x+left+4,b.y,b.w-left-8,b.h},14,fg,Center,400,enabled?1:.35f);
    }
    void separator(Box b){graphics().fill({b.x,b.y,b.w,1},0x222222);}
    void vertical(Box b){graphics().fill({b.x,b.y,1,b.h},0x393939);}
    void chevron(Box b,bool down=true,Color c=0x9e9e9e){
        auto& g=graphics();float x=b.cx(),y=b.cy();
        if(down){g.line(x-4,y-2,x,y+2,c,1.3f);g.line(x,y+2,x+4,y-2,c,1.3f);}
        else {g.line(x-2,y-4,x+2,y,c,1.3f);g.line(x+2,y,x-2,y+4,c,1.3f);}
    }
    void toggle(Box b,P p,wstring hint={}) {
        auto& g=graphics();b=b.center(66,30);Key key{A::Switch,int(p)};
        hit(key,b.pad(-3),std::move(hint));auto& m=toggles[(size_t)p];
        if(!m.running(now)&&m.end!=prefs[p])m.direct(float(prefs[p]));
        float v=m.at(now);if(m.running(now))animating=true;
        auto fill=blend(0x151515,blend(0x101010,accent,.29f),v);
        g.fill(b,0x050505,5);g.fill(b.pad(2),fill,3);
        float x=b.x+2+36*smooth(v);
        Box thumb{x,b.y+2,26,26};
        float h=hover(key);
        g.text(tr(L"ON"),{b.x+1,b.y,37,b.h},11,accent,Center,500,smooth((v-.62f)/.38f));
        g.text(tr(L"OFF"),{b.x+28,b.y,36,b.h},11,0xa0a0a0,Center,400,1-smooth(v/.38f));
        g.fill(thumb,blend(0x3c3c3c,accent,v),3);
        if(prefs[P::sheen]&&glassEnabled()){
            g.gradient(thumb,0xfff9ea,0xfff9ea,3,.18f*(.45f+h),0);
            g.stroke(thumb,0xfff9ea,3,.08f+.16f*h);
        }
    }
    void slider(Key key,Box b,float value,wstring hint={},bool centerZero=false,bool enabled=true) {
        auto& g=graphics();if(enabled)hit(key,b,std::move(hint));
        float h=enabled?hover(key):0;
        Box rail=b.center(b.w,min(20.f,b.h));float x=rail.x+4+(rail.w-8)*sat(value);
        g.fill(rail,0x090909,5);g.stroke(rail,0x242424,5,.8f);
        auto left=centerZero?rail.cx():rail.x+2;
        if(centerZero)g.fill({rail.cx()-.5f,rail.y+4,1,rail.h-8},0x414141);
        g.fill({min(x,left),rail.y+3,std::abs(left-x),rail.h-6},accent,3,enabled?.19f:.08f);
        if(!enabled)return;
        Box knob{x-4,rail.y+2,8,rail.h-4};
        if(h>0)g.fill(knob.pad(-3),accent,5,.14f*h);
        g.fill(knob,accent,3);
        if(glassEnabled()&&prefs[P::sheen])g.gradient(knob,0xfff9ea,0xfff9ea,3,.18f+.13f*h,0);
    }
    void combo(Key key,Box b,wstring_view value,bool enabled=true,wstring hint={}) {
        auto& g=graphics();if(enabled)hit(key,b,std::move(hint));
        float h=enabled?hover(key):0;
        g.fill(b,blend(0x1b1b1b,0x262626,h),5);
        g.stroke(b,0x303030,5,.2f+.5f*h);
        g.text(value,{b.x+13,b.y,b.w-46,b.h},14,0xbfbfbf,Left,400,enabled?1:.4f);
        chevron({b.r()-34,b.y,32,b.h},true,enabled?0xababab:0x555555);
    }
    void tabs(Box bar,const vector<wstring>& titles,int tab,const vector<wchar_t>& icons={}) {
        auto& g=graphics();
        float width=bar.w/float(titles.size());
        for(int i=0;i<int(titles.size());i++) {
            Box r{bar.x+i*width,bar.y,width,bar.h};
            Key key{A::Tab,i};float h=react(key,r.pad(2,5),{});
            float size=width<96?11.f:12.f;
            bool hasIcon=i<int(icons.size())&&icons[i]&&width>85;
            float offset=hasIcon?23.f:0;
            float space=min(width-12,g.measure(titles[i],size)+offset);
            Box t=r.center(space+3,r.h);
            if(hasIcon)g.glyph(icons[i],{t.x,r.y,17,r.h},15,i==tab?accent:0x868686);
            g.text(titles[i],{t.x+offset,r.y,t.w-offset,r.h},size,i==tab?0xf1f1f1:blend(0x9d9d9d,0xffffff,h),Center);
        }
        float i=float(tab);
        if(tabMotion.running(now)){
            float t=tabMotion.at(now);i=mix(float(previousTab),i,glass::expand(t));animating=true;
        }
        g.fill({bar.x+width*i+7,bar.b()-2,width-14,2},accent,1);
    }
    void editor(Field f,Box b,wstring_view placeholder,wchar_t symbol=0,bool multi=false) {
        auto& g=graphics();auto& e=input(f);Key k{A::Edit,int(f)};
        hit(k,b,{},true);bool focused=edit==f;
        g.fill(b,0x090909,5);g.stroke(b,focused?accent:0x313131,5,focused?.95f:.38f+hover(k)*.35f);
        if(symbol)g.glyph(symbol,{b.x+5,b.y,27,multi?34.f:b.h},16,0x999999);
        float left=symbol?36.f:12.f;
        Box content{b.x+left,b.y,b.w-left-12,b.h};
        bool clearable=(f==Field::Filter||f==Field::SideSearch||f==Field::HelpSearch||f==Field::PrefSearch)&&!e.text.empty();
        if(clearable)content.w-=21;
        if(focused)editBox=content;
        push(content);
        if(e.text.empty())g.text(placeholder,{content.x,content.y,content.w,multi?36.f:content.h},14,0x797979);
        int start=0,row=0,current=0;float lineH=24;
        if(multi)for(int i=0;i<e.pos;i++)if(e.text[i]==L'\n')current++;
        int firstLine=multi?max(0,current-max(1,int((content.h-10)/lineH))+1):0;
        do {
            size_t end=multi?e.text.find(L'\n',start):wstring::npos;
            if(end==wstring::npos)end=e.text.size();
            if(row>=firstLine){
                wstring_view s(e.text.data()+start,end-start);
                float y=content.y+(multi?6+lineH*(row-firstLine):0),h=multi?lineH:content.h;
                if(y>=content.b())break;
                bool selectedLine=focused&&e.pos>=start&&e.pos<=int(end);
                float cursor=selectedLine?g.measure(s.substr(0,e.pos-start)):0;
                if(selectedLine)e.offset=clamp(e.offset,max(0.f,cursor-content.w+3),cursor);
                float x=content.x-(selectedLine?e.offset:0);
                if(focused&&e.selected()&&e.last()>start&&e.first()<int(end)){
                    float l=g.measure(s.substr(0,max(0,e.first()-start)));
                    float rr=g.measure(s.substr(0,min(int(s.size()),e.last()-start)));
                    g.fill({x+l,y+h/2-10,rr-l,20},accent,2,.4f);
                }
                if(!s.empty())g.text(s,{x,y,selectedLine?max(content.w+e.offset+5,g.measure(s)+6):content.w,h},14,0xe5e5e5);
                if(selectedLine&&std::fmod(now-blink,1000.)<545)g.fill({x+cursor,y+h/2-9,1,18},0xfdfdfd);
            }
            start=int(end)+1;row++;
        }while(multi&&start<=e.size());
        pop();
        if(clearable)glyphButton({A::ClearText,int(f)},{b.r()-29,b.cy()-12,24,24},0xe711,tr(L"Clear"),12);
    }
    float beginScroll(Scroll id,Box b,float contentHeight) {
        auto& r=scroll(id);r.box=b;r.visible=true;
        r.limit=max(0.f,contentHeight-b.h);r.set(r.pos);
        push(b);return b.y-r.pos;
    }
    void endScroll(Scroll id){
        auto& r=scroll(id);pop();r.bar={};
        if(r.limit<=0||r.box.h<=24)return;
        float h=clamp(r.box.h*r.box.h/(r.limit+r.box.h),22.f,r.box.h);
        r.bar={r.box.r()-10,r.box.y+(r.box.h-h)*r.pos/r.limit,10,h};
        Key k{A::ScrollBar,int(id)};hit(k,r.bar,{},false);
        graphics().fill(r.bar.pad(2.5f,1),0x6a6a6a,3,(pressed.key==k||hot==k)?1:.65f);
    }
    void presentChoice(Box b,vector<Option> options,bool beside=false) {
        choice.anchor=b;choice.options=std::move(options);choice.beside=beside;
        choice.motion.open(now,ms(300));choice.current=-1;scroll(Scroll::Choice).pos=0;
        for(int i=0;i<int(choice.options.size());++i)if(choice.options[i].checked){choice.current=i;break;}
        focus={};edit=Field::None;invalidate();
    }
    void paintChoice() {
        if(!choice.shown())return;
        auto& g=graphics();
        float w=clamp(choice.anchor.w,210.f,400.f);
        if(choice.beside)w=265;
        float h=min(float(choice.options.size())*41+12,min(448.f,H-24));
        float x=choice.beside?choice.anchor.r()+7:choice.anchor.x;
        float y=choice.beside?choice.anchor.y-6:choice.anchor.b()+5;
        if(!choice.beside&&y+h>H-8&&choice.anchor.y>H*.5f)y=choice.anchor.y-h-4;
        Box b{clamp(x,8.f,max(8.f,W-w-8)),clamp(y,8.f,max(8.f,H-h-8)),w,h};
        float k=choice.motion.at(now);if(k<1)animating=true;
        b.y+=5*(1-smooth(k));
        choice.bounds=b;g.shadow(b);g.fill(b,0x191919,9);g.stroke(b,0x303030,9);
        hit(A::Background,b,{},false);
        float start=beginScroll(Scroll::Choice,b.pad(5,6),choice.options.size()*41.f);
        for(int i=0;i<int(choice.options.size());i++) {
            auto& o=choice.options[i];Box row{b.x+6,start+i*41,b.w-14,40};
            if(!row.intersect(clipBox).valid())continue;
            Key key{A::Pick,i};auto v=react(key,row,o.label);
            if(i==choice.current&&keyboard)g.fill(row,0xffffff,5,.06f);
            if(o.checked)g.checkmark({row.x+3,row.y,28,row.h},accent);
            g.text(o.label,{row.x+34,row.y,row.w-(o.detail.empty()?45.f:102.f),row.h},14,blend(0xc5c5c5,0xffffff,v));
            if(!o.detail.empty())g.text(o.detail,row.pad(10,0),12,0x959595,Right);
        }
        endScroll(Scroll::Choice);
    }
    void drawTip() {
        if(!prefs[P::hints]||!hot||pressed.key||keyboard||now-tipAt<600||choice.shown()||hot.a==A::Seek)return;
        auto item=findHit(mx,my);
        if(item.hint.empty()||item.key!=hot)return;
        auto& g=graphics();float width=min(min(470.f,W-20),g.measure(item.hint,12)+24);
        float y=item.b.y>52?item.b.y-40:item.b.b()+7;
        Box r{clamp(item.b.cx()-width*.5f,8.f,W-width-8),clamp(y,6.f,H-38),width,32};
        g.shadow(r,5,.6f);g.fill(r,0x1a1a1a,5);g.stroke(r,0x353535,5);
        g.text(item.hint,r.pad(8,0),12,0xe8e8e8,Center);
    }
    void drawMessage(){
        if(message.empty()||now>=messageEnd)return;
        auto& g=graphics();float width=min(W-35,g.measure(message,14,500)+43);
        float k=motion()?smooth(float(min((now-messageStart)/115,(messageEnd-now)/190))):1;
        if(k<1)animating=true;
        float y=isModal(ui.panel)?H-75:barValue*40+24;
        Box b{(W-width)*.5f,y-7*(1-k),width,40};
        g.fill(b,0x121212,9,.94f*k);g.stroke(b,messageImportant?accent:0x393939,9,.75f*k);
        g.text(message,b.pad(13,0),14,0xeaeaea,Center,500,k);
    }
