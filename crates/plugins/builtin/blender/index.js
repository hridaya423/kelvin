const model = kelvin.export.model({ format: params.format === "glTF" ? "glb" : "pcb3d", picture: true });
const scene = kelvin.blender.open({
  model: model.file,
  look: params.look.toLowerCase(),
  open: params.open,
  render: params.render,
  samples: params.samples,
});
const made = scene.opened ? "Opened in Blender" : scene.picture ? "Rendered the still" : scene.note;
return { summary: [made].filter(Boolean), model, scene };
