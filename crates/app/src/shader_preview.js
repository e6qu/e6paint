// Only the checked fragment module crosses this boundary. No user script runs as JS.
export async function preview_shader(code) {
    const dialog = document.createElement("dialog");
    dialog.setAttribute("aria-label", "WGSL preview");
    dialog.style.cssText = "background:#23253a;color:white;border:1px solid #57617e;border-radius:12px;padding:14px;max-width:90vw";
    const canvas = document.createElement("canvas");
    canvas.width = 720;
    canvas.height = 480;
    canvas.style.cssText = "display:block;width:min(78vw,720px);max-height:68vh;object-fit:contain";
    const caption = document.createElement("span");
    caption.textContent = "Compiling WGSL…";
    caption.setAttribute("role", "status");
    const button = (text, title) => {
        const b = document.createElement("button");
        b.type = "button";
        b.title = title;
        b.setAttribute("aria-label", title);
        b.textContent = text;
        b.style.cssText = "padding:6px 12px;margin:4px;cursor:pointer";
        dialog.append(b);
        return b;
    };
    const close = button("×", "Close shader preview");
    const play = button("▶", "Play or pause");
    const slider = document.createElement("input");
    slider.type = "range";
    slider.setAttribute("aria-label", "Progress");
    slider.min = "0";
    slider.max = "1";
    slider.step = "0.001";
    slider.value = "0";
    dialog.append(slider,caption,canvas);
    document.body.append(dialog);
    let device, frame;
    const stop = () => {
        cancelAnimationFrame(frame);
        frame = undefined;
        play.textContent = "▶";
    };
    const fail = error => {
        stop();
        caption.textContent = error.message;
        play.disabled = slider.disabled = true;
        canvas.hidden = true;
        canvas.style.display = "none";
    };
    close.onclick = () => dialog.close();
    dialog.onclose = () => {
        stop();
        device?.destroy();
        dialog.remove();
    };
    dialog.showModal();
    try {
        const adapter = await navigator.gpu?.requestAdapter();
        if (!adapter) throw new Error("WebGPU unavailable. Use scene playback or copy WGSL.");
        device = await adapter.requestDevice();
        if (!dialog.open) { device.destroy(); return; }
        device.addEventListener("uncapturederror", event => fail(event.error));
        device.lost.then(info => {
            if (dialog.open) fail(new Error("GPU device lost. " + info.message));
        });
        const context = canvas.getContext("webgpu");
        const format = navigator.gpu.getPreferredCanvasFormat();
        context.configure({ device, format });
        const vertex = device.createShaderModule({code:`
            @vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
                let v = array(vec2f(-1,-1),vec2f(3,-1),vec2f(-1,3));
                return vec4f(v[i],0,1);
            }`});
        const fragment = device.createShaderModule({code});
        const layout = device.createBindGroupLayout({entries:[0,1].map(binding=>({
            binding,visibility:GPUShaderStage.FRAGMENT,buffer:{type:"uniform"}
        }))});
        const pipeline = await device.createRenderPipelineAsync({
            layout:device.createPipelineLayout({bindGroupLayouts:[layout]}), vertex:{module:vertex,entryPoint:"vertex"},
            fragment:{module:fragment,entryPoint:"e6_fragment",targets:[{format}]}
        });
        if (!dialog.open) return;
        // A constant shader may reference neither uniform. An explicit layout
        // keeps the inputs stable as the source changes.
        const params = device.createBuffer({size:16,usage:GPUBufferUsage.UNIFORM|GPUBufferUsage.COPY_DST});
        const base = device.createBuffer({size:16,usage:GPUBufferUsage.UNIFORM|GPUBufferUsage.COPY_DST});
        device.queue.writeBuffer(base,0,new Float32Array([1,1,1,1]));
        const group = device.createBindGroup({layout:pipeline.getBindGroupLayout(0),entries:[
            {binding:0,resource:{buffer:params}}, {binding:1,resource:{buffer:base}}
        ]});
        const draw = () => {
            const t = slider.valueAsNumber;
            device.queue.writeBuffer(params,0,new Float32Array([canvas.width,canvas.height,t*28,t]));
            const encoder=device.createCommandEncoder();
            const pass=encoder.beginRenderPass({colorAttachments:[{view:context.getCurrentTexture().createView(),
                loadOp:"clear",storeOp:"store",clearValue:[0,0,0,1]}]});
            pass.setPipeline(pipeline);
            pass.setBindGroup(0,group);
            pass.draw(3);
            pass.end();
            device.queue.submit([encoder.finish()]);
            caption.textContent = "WebGPU · "+(t*100).toFixed(1)+"% · white input";
        };
        slider.oninput = () => {stop();draw();};
        play.onclick = () => {
            if (frame !== undefined) {stop();return;}
            play.textContent="Ⅱ";
            const start=performance.now()-slider.valueAsNumber*28000;
            const tick = async now => {
                if (!dialog.open || frame===undefined) return;
                slider.value=String(((now-start)/28000)%1);
                draw();
                await device.queue.onSubmittedWorkDone();
                if (frame!==undefined) frame=requestAnimationFrame(tick);
            };
            frame=requestAnimationFrame(tick);
        };
        draw();
    } catch (error) {
        fail(error);
    }
}
