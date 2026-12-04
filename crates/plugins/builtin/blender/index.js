const model = kelvin.export.model({ format: params.format === "glTF" ? "glb" : "pcb3d", picture: true });
const scene = kelvin.blender.open({
  model: model.file,
  look: params.look.toLowerCase(),
  open: params.open,
  render: params.render,
  samples: params.samples,
});
return { model, scene };
