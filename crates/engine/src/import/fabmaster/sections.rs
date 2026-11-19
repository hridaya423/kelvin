// Port of KiCad 10.0.8 pcbnew/pcb_io/fabmaster/import_fabmaster.cpp: processCustomPads, processGeometry,
// processVias, processTraces, processFootprints, processPins and processNets.

use crate::pcb::units::ki_round;

use super::model::{wx, Bytes, Component, Fabmaster, FmVia, GeomGraphic, GraphicData, GraphicElement, Pin, SingleRow, Trace};
use super::read::{read_double, scan_ints, IoResult, NO_SECTION};

/// The columns of the graphic data fields 1 to 9.
const GRAPHIC_DATA_COLUMNS: [&str; 9] =
    ["GRAPHICDATA1", "GRAPHICDATA2", "GRAPHICDATA3", "GRAPHICDATA4", "GRAPHICDATA5", "GRAPHICDATA6", "GRAPHICDATA7", "GRAPHICDATA8", "GRAPHICDATA9"];

fn graphic_data(row: &SingleRow, name_col: usize, data_cols: &[usize; 9]) -> GraphicData {
    let cell = |i: usize| row[data_cols[i]].clone();
    GraphicData {
        graphic_dataname: row[name_col].clone(),
        graphic_data1: cell(0),
        graphic_data2: cell(1),
        graphic_data3: cell(2),
        graphic_data4: cell(3),
        graphic_data5: cell(4),
        graphic_data6: cell(5),
        graphic_data7: cell(6),
        graphic_data8: cell(7),
        graphic_data9: cell(8),
    }
}

impl Fabmaster {
    fn graphic_data_columns(&self, row: usize) -> IoResult<[usize; 9]> {
        let mut cols = [0; 9];
        for (col, name) in cols.iter_mut().zip(GRAPHIC_DATA_COLUMNS) {
            *col = self.get_col_from_name(row, name)?;
        }
        Ok(cols)
    }

    /// The start of every section reader: the first data row, the header length and the scale of the `J` row, or
    /// `None` when the section cannot be read.
    fn section_start(&mut self, row: usize) -> Option<(usize, usize, f64)> {
        let rownum = row + 2;
        if rownum >= self.rows.len() {
            return None;
        }
        let header_len = self.rows[row].len();
        let scale_factor = self.process_scale_factor(row + 1);
        if scale_factor <= 0.0 {
            return None;
        }
        Some((rownum, header_len, scale_factor))
    }

    /// The data row at `rownum`, or `None` after logging a row of the wrong size.
    fn data_row(&mut self, rownum: usize, header_len: usize) -> Option<SingleRow> {
        let cells = self.rows[rownum].clone();
        if cells.len() != header_len {
            self.log_row_size(rownum, header_len, cells.len());
            return None;
        }
        Some(cells)
    }

    /// `FABMASTER::processCustomPads`: the graphic elements of each `FIG_SHAPE` pad shape, in board coordinates.
    pub fn process_custom_pads(&mut self, row: usize) -> IoResult<i64> {
        let Some((mut rownum, header_len, scale_factor)) = self.section_start(row) else { return Ok(NO_SECTION) };
        let col = |name| self.get_col_from_name(row, name);
        let pad_subclass_col = col("SUBCLASS")?;
        let pad_shape_name_col = col("PADSHAPENAME")?;
        let pad_grdata_name_col = col("GRAPHICDATANAME")?;
        let _pad_grdata_num_col = col("GRAPHICDATANUMBER")?;
        let pad_record_tag_col = col("RECORDTAG")?;
        let data_cols = self.graphic_data_columns(row)?;
        let pad_stack_name_col = self.get_col_from_name(row, "PADSTACKNAME")?;
        let pad_refdes_col = self.get_col_from_name(row, "REFDES")?;
        let pad_pin_num_col = self.get_col_from_name(row, "PINNUMBER")?;
        const PREFIX: &[u8] = b"FIG_SHAPE ";
        while self.is_data_row(rownum) {
            let at = rownum;
            rownum += 1;
            let Some(cells) = self.data_row(at, header_len) else { continue };
            let pad_layer = &cells[pad_subclass_col];
            let pad_shape_name = &cells[pad_shape_name_col];
            let pad_record_tag = &cells[pad_record_tag_col];
            let gr_data = graphic_data(&cells, pad_grdata_name_col, &data_cols);
            let pad_stack_name = &cells[pad_stack_name_col];
            let pad_refdes = &cells[pad_refdes_col];
            let pad_pin_num = &cells[pad_pin_num_col];
            if pad_shape_name.len() <= PREFIX.len() || !pad_shape_name.starts_with(PREFIX) {
                continue;
            }
            let mut tag = [-1, -1];
            if scan_ints(pad_record_tag, &mut tag) != 2 {
                let message = format!("Invalid format for id string '{}' in custom pad row {at}.", wx(pad_record_tag));
                self.log.error(&message);
                continue;
            }
            let [id, seq] = tag;
            let name: Bytes = [&pad_shape_name[PREFIX.len()..], b"_", pad_refdes, b"_", pad_pin_num].concat();
            self.pad_shapes.entry(name.clone()).or_default();
            match self.process_graphic(&gr_data, scale_factor) {
                Some(mut gr_item) => {
                    gr_item.layer = pad_layer.clone();
                    gr_item.refdes = pad_refdes.clone();
                    gr_item.seq = seq;
                    gr_item.subseq = 0;
                    let custom_pad = self.pad_shapes.get_mut(&name).expect("the pad shape was inserted");
                    if !custom_pad.elements.entry(id).or_default().insert(gr_item) {
                        let message = format!("Could not insert graphical item {seq} into padstack '{}'.", wx(pad_stack_name));
                        self.log.error(&message);
                    }
                }
                None => {
                    let message = format!("Unrecognized pad shape primitive '{}' in row {at}.", wx(&gr_data.graphic_dataname));
                    self.log.error(&message);
                }
            }
        }
        Ok((rownum - row) as i64)
    }

    /// `FABMASTER::processGeometry`: the board graphics, and the graphics of each component by record id.
    pub fn process_geometry(&mut self, row: usize) -> IoResult<i64> {
        let Some((mut rownum, header_len, scale_factor)) = self.section_start(row) else { return Ok(NO_SECTION) };
        let geo_name_col = self.get_col_from_name(row, "GRAPHICDATANAME")?;
        let _geo_num_col = self.get_col_from_name(row, "GRAPHICDATANUMBER")?;
        let geo_tag_col = self.get_col_from_name(row, "RECORDTAG")?;
        let data_cols = self.graphic_data_columns(row)?;
        let geo_subclass_col = self.get_col_from_name(row, "SUBCLASS")?;
        let _geo_sym_name_col = self.get_col_from_name(row, "SYMNAME")?;
        let geo_refdes_col = self.get_col_from_name(row, "REFDES")?;
        while self.is_data_row(rownum) {
            let at = rownum;
            rownum += 1;
            let Some(cells) = self.data_row(at, header_len) else { continue };
            let geo_tag = &cells[geo_tag_col];
            let gr_data = graphic_data(&cells, geo_name_col, &data_cols);
            let geo_refdes = &cells[geo_refdes_col];
            let mut tag = [-1, -1, 0];
            if scan_ints(geo_tag, &mut tag) < 2 {
                let message = format!("Invalid format for record_tag string '{}' in row {at}.", wx(geo_tag));
                self.log.error(&message);
                continue;
            }
            let [id, seq, subseq] = tag;
            let Some(mut gr_item) = self.process_graphic(&gr_data, scale_factor) else { continue };
            let subclass = cells[geo_subclass_col].clone();
            gr_item.layer = subclass.clone();
            gr_item.seq = seq;
            gr_item.subseq = subseq;
            let new_graphic = || GeomGraphic { subclass: subclass.clone(), id, elements: GraphicElement::default() };
            if geo_refdes.is_empty() {
                if self.board_graphics.last().is_none_or(|graphic| graphic.id != id) {
                    self.board_graphics.push(new_graphic());
                }
                self.board_graphics.last_mut().expect("a graphic was pushed").elements.insert(gr_item);
            } else {
                let graphics = self.comp_graphics.entry(geo_refdes.clone()).or_default();
                graphics.entry(id).or_insert_with(new_graphic).elements.insert(gr_item);
            }
        }
        Ok((rownum - row) as i64)
    }

    /// `FABMASTER::processVias`.
    pub fn process_vias(&mut self, row: usize) -> IoResult<i64> {
        let Some((mut rownum, header_len, scale_factor)) = self.section_start(row) else { return Ok(NO_SECTION) };
        let viax_col = self.get_col_from_name(row, "VIAX")?;
        let viay_col = self.get_col_from_name(row, "VIAY")?;
        let padstack_name_col = self.get_col_from_name(row, "PADSTACKNAME")?;
        let net_name_col = self.get_col_from_name(row, "NETNAME")?;
        let _test_point_col = self.get_col_from_name(row, "TESTPOINT")?;
        while self.is_data_row(rownum) {
            let at = rownum;
            rownum += 1;
            let Some(cells) = self.data_row(at, header_len) else { continue };
            self.vias.push(FmVia {
                x: ki_round(read_double(&cells[viax_col]) * scale_factor),
                y: -ki_round(read_double(&cells[viay_col]) * scale_factor),
                padstack: cells[padstack_name_col].clone(),
                net: cells[net_name_col].clone(),
            });
        }
        Ok((rownum - row) as i64)
    }

    /// `FABMASTER::processTraces`: etch, zones, reference designator texts and other drawings, grouped by record id.
    pub fn process_traces(&mut self, row: usize) -> IoResult<i64> {
        let Some((mut rownum, header_len, scale_factor)) = self.section_start(row) else { return Ok(NO_SECTION) };
        let class_col = self.get_col_from_name(row, "CLASS")?;
        let layer_col = self.get_col_from_name(row, "SUBCLASS")?;
        let grdata_name_col = self.get_col_from_name(row, "GRAPHICDATANAME")?;
        let _grdata_num_col = self.get_col_from_name(row, "GRAPHICDATANUMBER")?;
        let tag_col = self.get_col_from_name(row, "RECORDTAG")?;
        let data_cols = self.graphic_data_columns(row)?;
        let netname_col = self.get_col_from_name(row, "NETNAME")?;
        while self.is_data_row(rownum) {
            let at = rownum;
            rownum += 1;
            let cells = self.rows[at].clone();
            if cells.len() != header_len {
                let message = format!("Invalid row size in row {at}.  Expecting {header_len} elements but found {}.", cells.len());
                self.log.error(&message);
                continue;
            }
            let gr_data = graphic_data(&cells, grdata_name_col, &data_cols);
            let geo_tag = &cells[tag_col];
            let mut tag = [-1, -1, 0];
            if scan_ints(geo_tag, &mut tag) < 2 {
                let message = format!("Invalid format for record_tag string '{}' in row {at}.", wx(geo_tag));
                self.log.error(&message);
                continue;
            }
            let [id, seq, subseq] = tag;
            let Some(mut gr_item) = self.process_graphic(&gr_data, scale_factor) else { continue };
            let new_trace =
                Trace { lclass: cells[class_col].clone(), layer: cells[layer_col].clone(), netname: cells[netname_col].clone(), segment: GraphicElement::default() };
            gr_item.layer = cells[layer_col].clone();
            gr_item.seq = seq;
            gr_item.subseq = subseq;
            let lclass = new_trace.lclass.as_slice();
            if lclass == b"REF DES" {
                self.refdes.entry(id).or_insert(new_trace).segment.insert(gr_item);
            } else if lclass == b"DEVICE TYPE" || lclass == b"COMPONENT VALUE" || lclass == b"TOLERANCE" {
            } else {
                let set = if gr_item.width == 0 { &mut self.zones } else { &mut self.traces };
                if !set.entry(id).or_insert(new_trace).segment.insert(gr_item) {
                    self.log.error(&format!("Duplicate item for ID {id} and sequence {seq} in row {at}."));
                }
            }
        }
        Ok((rownum - row) as i64)
    }

    /// `FABMASTER::processFootprints`: the placed components, by reference designator.
    pub fn process_footprints(&mut self, row: usize) -> IoResult<i64> {
        let Some((mut rownum, header_len, scale_factor)) = self.section_start(row) else { return Ok(NO_SECTION) };
        let mut cols = Vec::new();
        for name in [
            "REFDES", "COMPCLASS", "COMPPARTNUMBER", "COMPHEIGHT", "COMPDEVICELABEL", "COMPINSERTIONCODE", "SYMTYPE", "SYMNAME", "SYMMIRROR",
            "SYMROTATE", "SYMX", "SYMY", "COMPVALUE", "COMPTOL", "COMPVOLTAGE",
        ] {
            cols.push(self.get_col_from_name(row, name)?);
        }
        let (refdes_col, symname_col, symmirror_col, symrotate_col, symx_col, symy_col, compvalue_col) =
            (cols[0], cols[7], cols[8], cols[9], cols[10], cols[11], cols[12]);
        while self.is_data_row(rownum) {
            let at = rownum;
            rownum += 1;
            let Some(cells) = self.data_row(at, header_len) else { continue };
            let comp_refdes = &cells[refdes_col];
            if cells[symx_col].is_empty() || cells[symy_col].is_empty() || cells[symrotate_col].is_empty() {
                let message = format!(
                    "Missing X, Y, or rotation data in row {at} for refdes {}. This may be an unplaced component.",
                    wx(comp_refdes)
                );
                self.log.error(&message);
                continue;
            }
            let cmp = Component {
                refdes: wx(comp_refdes).into_bytes(),
                name: cells[symname_col].clone(),
                mirror: cells[symmirror_col] == b"YES",
                rotate: read_double(&cells[symrotate_col]),
                x: ki_round(read_double(&cells[symx_col]) * scale_factor),
                y: -ki_round(read_double(&cells[symy_col]) * scale_factor),
                value: cells[compvalue_col].clone(),
            };
            self.components.entry(cmp.refdes.clone()).or_default().push(cmp);
        }
        Ok((rownum - row) as i64)
    }

    /// `FABMASTER::processPins`: the pins of each component, keyed by its reference designator, or by its symbol name
    /// when the reference designator is empty.
    pub fn process_pins(&mut self, row: usize) -> IoResult<i64> {
        let Some((mut rownum, header_len, scale_factor)) = self.section_start(row) else { return Ok(NO_SECTION) };
        let mut cols = Vec::new();
        for name in ["SYMNAME", "SYMMIRROR", "PINNAME", "PINNUMBER", "PINX", "PINY", "PADSTACKNAME", "REFDES", "PINROTATION", "TESTPOINT"] {
            cols.push(self.get_col_from_name(row, name)?);
        }
        while self.is_data_row(rownum) {
            let at = rownum;
            rownum += 1;
            let Some(cells) = self.data_row(at, header_len) else { continue };
            let pin = Pin {
                name: cells[cols[0]].clone(),
                mirror: cells[cols[1]] == b"YES",
                pin_number: cells[cols[3]].clone(),
                pin_x: ki_round(read_double(&cells[cols[4]]) * scale_factor),
                pin_y: -ki_round(read_double(&cells[cols[5]]) * scale_factor),
                padstack: cells[cols[6]].clone(),
                refdes: cells[cols[7]].clone(),
                rotation: read_double(&cells[cols[8]]),
            };
            let pin_key = if pin.refdes.is_empty() { pin.name.clone() } else { pin.refdes.clone() };
            self.pins.entry(pin_key).or_default().entry(pin.pin_number.clone()).or_insert(pin);
        }
        Ok((rownum - row) as i64)
    }

    /// `FABMASTER::processNets`: the net of each pin, and the set of net names.
    pub fn process_nets(&mut self, row: usize) -> IoResult<i64> {
        let Some((mut rownum, header_len, _)) = self.section_start(row) else { return Ok(NO_SECTION) };
        let mut cols = Vec::new();
        for name in ["NETNAME", "REFDES", "PINNUMBER", "PINNAME", "PINGROUND", "PINPOWER"] {
            cols.push(self.get_col_from_name(row, name)?);
        }
        while self.is_data_row(rownum) {
            let at = rownum;
            rownum += 1;
            let Some(cells) = self.data_row(at, header_len) else { continue };
            let name = cells[cols[0]].clone();
            self.pin_nets.entry((cells[cols[1]].clone(), cells[cols[2]].clone())).or_insert_with(|| name.clone());
            self.netnames.insert(name);
        }
        Ok((rownum - row) as i64)
    }
}
