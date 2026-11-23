| class | present | in KiCad | not yet present |
| --- | --- | --- | --- |
| ARC_MID | 4 | 4 |  |
| ActionPlugin | 8 | 8 |  |
| BASE_SET | 0 | 0 |  |
| BOARD | 89 | 214 | AddArea, AddListener, AddNative, AddVariant, AllConnectedItems, BoardOutline, BuildListOfNets, BulkRemoveStaleTeardrops, CacheAndReturnItemById, CacheChildrenById, CacheItemById, CacheItemSubtreeById, CacheTriangulation, ClearItemByIdCache, ClearProject, ConvertBrdLayerToPolygonalContours, ConvertCrossReferencesToKIIDs, ConvertKIIDsToCrossReferences, CopyVariant, DeleteAllFootprints, DeleteMARKERs, DeleteVariant, DetachAllFootprints, DpCoupledNet, EmbedFonts, FillItemMap, FinalizeBulkAdd, FinalizeBulkRemove, FixupEmbeddedData, FlipLayer, Generators, GetBoardPolygonOutlines, GetCachedItemById, GetComponentClassManager, GetConnectivity, GetContextualTextVars, GetEmbeddedFiles, GetFonts, GetHistoryLifetimeToken, GetItemByIdCache, GetItemSet, GetLengthCalculation, GetMaxClearanceValue, GetNetClassAssignmentCandidates, GetNetClasses, GetPageSettings, GetProject, GetSortedPadListByXthenYCoord, GetStackupOrDefault, GetTimeStamp, GetTrackLength, GetVariantNames, GetVisibleElements, GroupsSanityCheck, GroupsSanityCheckInternal, IncrementTimeStamp, InitializeClearanceCache, InvalidateClearanceCache, IsItemIndexedById, LegacyTeardrops, MapNets, MatchDpSuffix, OnItemChanged, OnItemsChanged, OnItemsCompositeUpdate, OnRatsnestChanged, Points, ProjectElementType, RebindItemUuid, RecordDRCExclusions, RemoveAll, RemoveAllItemsOnLayer, RemoveAllListeners, RemoveListener, RemoveNative, RemoveUnusedNets, RenameVariant, RepairDuplicateItemUuids, ResolveDRCExclusions, ResolveItem, ResolveTextVar, RunOnNestedEmbeddedFiles, SanitizeNetcodes, Save, SaveToHistory, SetAreasNetCodesFromNetNames, SetCurrentVariant, SetDesignSettings, SetEmbeddedFilesDelegate, SetFileFormatVersionAtLoad, SetGenerator, SetLayerDescr, SetLayerName, SetLayerType, SetLegacyTeardrops, SetPageSettings, SetProject, SetProperties, SetTitleBlock, SetVariantDescription, SetVariantNames, SetVisibleElements, SynchronizeComponentClasses, SynchronizeNetsAndNetClasses, SynchronizeProperties, SynchronizeTuningProfileProperties, TestZoneIntersection, UncacheChildrenById, UncacheItemById, UncacheItemByPtr, UncacheItemSubtreeById, UpdateBoardOutline, UpdateRatsnestExclusions, UpdateUserUnits, m_DeflatedZoneOutlineCache, m_LegacyCopperEdgeClearanceLoaded, m_LegacyDesignSettingsLoaded, m_LegacyNetclassesLoaded, m_LegacyVisibleItems, m_LegacyVisibleLayers, m_SolderMaskBridges, m_ZoneBBoxCache, m_ZoneIsolatedIslandsMap, m_ZonesByNameCache, m_maxClearanceValue |
| BOARD_CONNECTED_ITEM | 22 | 37 | GetClearanceOverrides, GetOwnClearance, GetTeardropParams, PackNet, SetLocalRatsnestVisible, SetTeardropAllowSpanTwoTracks, SetTeardropBestLengthRatio, SetTeardropBestWidthRatio, SetTeardropCurved, SetTeardropMaxLength, SetTeardropMaxTrackWidth, SetTeardropMaxWidth, SetTeardropPreferZoneConnections, SetTeardropsEnabled, UnpackNet |
| BOARD_DESIGN_SETTINGS | 93 | 131 | CloneFrom, GetBiggestClearanceValue, GetBoardThickness, GetCurrentDiffPairViaGap, GetCurrentNetClassName, GetDefaultZoneSettings, GetHolePlatingThickness, GetSeverity, GetSmallestClearanceValue, GetStackupDescriptor, GetTeadropParamsList, GetUserDefinedLayerCount, Ignore, LoadFromFile, SetAuxOrigin, SetBoardThickness, SetCopperLayerCount, SetDefaultMasterPad, SetDefaultZoneSettings, SetEnabledLayers, SetGridOrigin, SetUserDefinedLayerCount, m_DRCSeverities, m_DefaultFPTextItems, m_DiffPairMeanderSettings, m_DrcExclusionComments, m_DrcExclusions, m_LineThickness, m_SingleTrackMeanderSettings, m_SkewMeanderSettings, m_TeardropParamsList, m_TextItalic, m_TextSize, m_TextThickness, m_TextUpright, m_UserLayerNames, m_ZoneKeepExternalFillets, m_ZoneLayerProperties |
| BOARD_ITEM | 35 | 62 | Cast, CopyFrom, DRC, DeleteStructure, GetEffectiveShape, GetFontMetrics, GetStroke, INSTANCE_TO_INSTANCE, IsTented, LayerMaskDescribe, Mirror, Normalize, NormalizeForCompare, ResetUuid, ResetUuidDirect, RunOnChildren, SetFPRelativePosition, SetIsKnockout, SetLayerSet, SetStartEnd, SetStroke, SetUuid, SetUuidDirect, Similarity, StyleFromSettings, TransformShapeToPolySet, TransformShapeToPolygon |
| BOARD_ITEM_CONTAINER | 0 | 6 | class absent |
| BOARD_LISTENER | 0 | 10 | class absent |
| BOX2I | 47 | 47 |  |
| CLIPPER_Z_VALUE | 2 | 2 |  |
| CN_DISJOINT_NET_ENTRY | 0 | 5 | class absent |
| COLOR4D | 36 | 36 |  |
| CONNECTIVITY_DATA | 0 | 39 | class absent |
| CompareByUuid | 0 | 0 |  |
| D356_RECORD | 17 | 17 |  |
| DELETED_BOARD_ITEM | 0 | 2 | class absent |
| DIFF_PAIR_DIMENSION | 3 | 3 |  |
| DRAWINGS | 9 | 22 | assign, begin, end, erase, get_allocator, iterator, pop_back, pop_front, push_front, rbegin, rend, resize, swap |
| DRILL_PRECISION | 3 | 3 |  |
| DRILL_SPAN | 9 | 9 |  |
| DRILL_TOOL | 9 | 9 |  |
| EDA_ANGLE | 26 | 26 |  |
| EDA_GROUP | 0 | 12 | class absent |
| EDA_ITEM | 30 | 63 | ClearBrightened, ClearEditFlags, ClearSelected, ClearTempFlags, DisambiguateItemDescription, GetBoundingBox, GetEmbeddedFiles, GetEmbeddedFonts, GetItemDescription, GetMenuImage, GetMsgPanelInfo, GetParentGroup, GetPosition, HitTest, IsLocked, Matches, RenderAsBitmap, Replace, SetBrightened, SetForceVisible, SetIsRollover, SetIsShownAsBitmap, SetLocked, SetModified, SetParent, SetParentGroup, SetPosition, SetSelected, Sort, ViewBBox, ViewGetLayers, Visit, XorFlags |
| EDA_IU_SCALE | 9 | 9 |  |
| EDA_SHAPE | 44 | 96 | CalcArcAngles, Compare, Deserialize, GetHatchLines, GetHatching, GetLineStyle, MakeEffectiveShapes, MakeEffectiveShapesForHitTesting, MakeEffectiveShapesForStroking, RebuildBezierToSegmentsPointsList, Serialize, SetArcAngle, SetArcAngleAndEnd, SetArcGeometry, SetBezierC1, SetBezierC2, SetBottom, SetCachedArcData, SetCenter, SetCenterX, SetCenterY, SetCornerRadius, SetEnd, SetEndX, SetEndY, SetFillColor, SetFillMode, SetFillModeProp, SetFilled, SetHatchingDirty, SetIsProxyItem, SetLeft, SetLineColor, SetLineStyle, SetPolyPoints, SetPolyShape, SetRadius, SetRectangle, SetRectangleHeight, SetRectangleWidth, SetRight, SetShape, SetStart, SetStartX, SetStartY, SetTop, SetWidth, ShapeGetMsgPanelInfo, Similarity, SwapShape, TransformShapeToPolygon, UpdateHatching |
| EDA_SHAPE_HATCH_CACHE_DATA | 2 | 2 |  |
| EDA_TEXT | 61 | 95 | AddRenderCacheGlyph, ClearBoundingBoxCache, ClearRenderCache, Compare, CopyText, Deserialize, Empty, EvaluateText, FlipHJustify, Format, GetDrawFont, GetFont, GetInterline, GetLinePositions, GetRenderCache, GetTextBox, Print, RemoveHyperlink, Replace, ResolveFont, Serialize, SetActiveUrl, SetAutoThickness, SetFont, SetFontProp, SetHyperlink, SetTextColor, SetUnresolvedFontName, SetupRenderCache, Similarity, SwapAttributes, SwapText, TextHitTest, ValidateHyperlink |
| EXCELLON_WRITER | 5 | 5 |  |
| EXPORTER_VRML | 1 | 1 |  |
| FILE_LINE_READER | 3 | 3 |  |
| FILE_OUTPUTFORMATTER | 0 | 0 |  |
| FOOTPRINT | 94 | 195 | Add3DModel, AddNative, AddNetTiePadGroup, AddVariant, ApplyDefaultSettings, AutoPositionFields, BuildCourtyardCaches, BuildNetTieCache, CheckClippedSilk, CheckFootprintAttributes, CheckNetTiePadGroups, CheckNetTies, CheckPads, CheckShortingPads, ClearAllNets, ClearNetTiePadGroups, ClearTransientComponentClassNames, CoverageRatio, DeleteVariant, Deserialize, DuplicateItem, EmbedFonts, FixUpPadsForBoard, FixUuids, FootprintNeedsUpdate, GetBoundingHull, GetCachedCourtyard, GetComponentClass, GetContextualTextVars, GetCourtyard, GetCoverageArea, GetDNPForVariant, GetEffectiveShape, GetEmbeddedFiles, GetExcludedFromBOMForVariant, GetExcludedFromPosFilesForVariant, GetFieldShownText, GetFieldValueForVariant, GetFonts, GetFpPadsLocalBbox, GetJumperPadGroup, GetLayerBoundingBox, GetNetTieCache, GetNetTiePads, GetNextFieldOrdinal, GetNextPadNumber, GetPad, GetSearchTerms, GetStaticComponentClass, GetTransientComponentClassNames, GetUnitInfo, GetVariant, GetVariants, Groups, HasVariant, HitTest, HitTestAccurate, HitTestOnLayer, IncrementReference, InvalidateComponentClassCache, InvalidateGeometryCaches, IsLibNameValid, JumperPadGroups, MapPadNumbersToNetTieGroups, Models, MoveAnchorPosition, Points, RecomputeComponentClass, RemoveNative, RenameVariant, ResolveComponentClassNames, ResolveTextVar, Serialize, SetAllowMissingCourtyard, SetAllowSolderMaskBridges, SetDuplicatePadNumbersAreJumpers, SetFPID, SetFPIDAsString, SetField, SetFields, SetFileFormatVersionAtLoad, SetFilters, SetInitialComments, SetIsPlaced, SetLink, SetNeedsPlaced, SetPath, SetPrivateLayers, SetSheetfile, SetSheetname, SetStackupLayers, SetStackupMode, SetStaticComponentClass, SetTransientComponentClassNames, SetUnitInfo, SetVariant, StringLibNameInvalidChars, TransformFPShapesToPolySet, TransformFPTextToPolySet, TransformPadsToPolySet, ViewGetLOD |
| FOOTPRINTS | 22 | 22 |  |
| FOOTPRINT_COURTYARD_CACHE_DATA | 4 | 4 |  |
| FOOTPRINT_GEOMETRY_CACHE_DATA | 6 | 6 |  |
| FOOTPRINT_VARIANT | 12 | 12 |  |
| FP_3DMODEL | 6 | 6 |  |
| FP_CACHE | 0 | 11 | class absent |
| FP_CACHE_ENTRY | 0 | 3 | class absent |
| FP_UNIT_INFO | 2 | 2 |  |
| FilePlugin | 0 | 0 |  |
| FootprintWizardParameter | 9 | 9 |  |
| FootprintWizardPlugin | 29 | 29 |  |
| GAL_SET | 4 | 4 |  |
| GENDRILL_WRITER_BASE | 14 | 14 |  |
| GENERATORS | 22 | 22 |  |
| GERBER_JOBFILE_WRITER | 3 | 3 |  |
| GERBER_WRITER | 3 | 3 |  |
| GROUPS | 22 | 22 |  |
| HIGH_LIGHT_INFO | 0 | 0 |  |
| HOLE_INFO | 31 | 31 |  |
| INPUTSTREAM_LINE_READER | 0 | 0 |  |
| IO_ERROR | 5 | 5 |  |
| IPC356D_WRITER | 1 | 2 | SetDoNotExportUnconnectedPads |
| ISOLATED_ISLANDS | 2 | 2 |  |
| ITEM_FIELD_CACHE_KEY | 2 | 2 |  |
| ITEM_SELECTOR_LAYER_CACHE_KEY | 4 | 4 |  |
| JOBFILE_PARAMS | 2 | 2 |  |
| KIID | 13 | 14 | Hash |
| KIID_NIL_SET_RESET | 0 | 0 |  |
| KIID_PATH | 3 | 3 |  |
| KIID_VECT_LIST | 22 | 22 |  |
| KI_PARAM_ERROR | 1 | 1 |  |
| KiCadPlugin | 3 | 3 |  |
| LAYER | 9 | 9 |  |
| LAYERS_CHECKED | 2 | 2 |  |
| LIB_ID | 21 | 21 |  |
| LINE_READER | 5 | 5 |  |
| LSEQ | 1 | 1 |  |
| LSET | 48 | 48 |  |
| MAP_STRING_STRING | 25 | 25 |  |
| MARKERS | 22 | 22 |  |
| MARKER_BASE | 0 | 23 | class absent |
| NETCLASS | 33 | 105 | ContainsNetclassWithName, Default, Deserialize, GetBusWidthParent, GetClass, GetClearanceParent, GetConstituentOwners, GetDescription, GetDiffPairGapParent, GetDiffPairViaGapParent, GetDiffPairWidthParent, GetHumanReadableName, GetLineStyle, GetLineStyleOpt, GetLineStyleParent, GetPcbColor, GetPcbColorParent, GetSchematicColor, GetSchematicColorParent, GetTrackWidthParent, GetTuningProfileParent, GetViaDiameterParent, GetViaDrillParent, GetWireWidthParent, GetuViaDiameter, GetuViaDiameterOpt, GetuViaDiameterParent, GetuViaDrill, GetuViaDrillOpt, GetuViaDrillParent, HasLineStyle, HasPcbColor, HasuViaDiameter, HasuViaDrill, ResetParameters, ResetParents, Serialize, SetBusWidth, SetBusWidthParent, SetClearance, SetClearanceParent, SetConstituentNetclasses, SetConstituentOwners, SetDescription, SetDiffPairGap, SetDiffPairGapParent, SetDiffPairViaGap, SetDiffPairViaGapParent, SetDiffPairWidth, SetDiffPairWidthParent, SetLineStyle, SetLineStyleParent, SetName, SetPcbColor, SetPcbColorParent, SetPriority, SetSchematicColor, SetSchematicColorParent, SetTrackWidth, SetTrackWidthParent, SetTuningProfile, SetTuningProfileParent, SetViaDiameter, SetViaDiameterParent, SetViaDrill, SetViaDrillParent, SetWireWidth, SetWireWidthParent, SetuViaDiameter, SetuViaDiameterParent, SetuViaDrill, SetuViaDrillParent |
| NETCODES_MAP | 25 | 25 |  |
| NETINFO_ITEM | 11 | 18 | Clear, GetNetClass, GetNetClassSlow, IsCurrent, SetIsCurrent, SetNetClass, SetParent |
| NETINFO_LIST | 4 | 10 | GetParent, ORPHANED, OrphanedItem, RebuildDisplayNetnames, UNCONNECTED, m_DisplayNetnamesDirty |
| NETNAMES_MAP | 25 | 25 |  |
| NET_SETTINGS | 5 | 32 | AppendNetclassLabelAssignment, ClearAllCaches, ClearCacheForNet, ClearNetColorAssignments, ClearNetclassLabelAssignment, ClearNetclassLabelAssignments, ClearNetclassPatternAssignments, ClearNetclasses, ForEachBusMember, GetCachedEffectiveNetClass, GetCompositeNetclasses, GetNetColorAssignments, GetNetclassLabelAssignments, GetNetclassPatternAssignments, HasEffectiveNetClass, HasNetclassLabelAssignment, ParseBusGroup, ParseBusVector, RecomputeEffectiveNetclasses, RenameNetPathPrefix, SetDefaultNetclass, SetNetColorAssignment, SetNetclass, SetNetclassLabelAssignment, SetNetclassPatternAssignment, SetNetclassPatternAssignments, SetNetclasses |
| OUTPUTFORMATTER | 5 | 5 |  |
| PAD | 125 | 234 | AddPrimitive, AddPrimitivePoly, AddPrimitiveShape, ApertureMask, AppendPrimitives, BuildEffectivePolygon, BuildEffectiveShapes, CanFlashLayer, CheckPad, ClearSecondaryDrillSize, ClearTertiaryDrillSize, ClearZoneLayerOverrides, ClonePad, Compare, ConditionallyFlashed, ConnSMDMask, DeletePrimitivesList, Deserialize, FlipPrimitives, GetAnchorPadShape, GetBackPostMachining, GetBoundingRadius, GetCustomShapeAsPolygon, GetCustomShapeInZoneOpt, GetEffectivePolygon, GetEffectiveShape, GetFrontPostMachining, GetOwnClearance, GetPostMachiningKnockout, GetPrimaryDrillCapped, GetPrimaryDrillFilled, GetPrimitives, GetSolderMaskExpansion, GetSolderPasteMargin, GetZoneLayerOverride, HasExplicitDefinitionForLayer, HitTest, ImportSettingsFrom, IsBackdrilledOrPostMachined, PTHMask, Recombine, ReplacePrimitives, SMDMask, SameLogicalPadAs, Serialize, SetAnchorPadShape, SetBackPostMachining, SetBackPostMachiningAngle, SetBackPostMachiningDepth, SetBackPostMachiningMode, SetBackPostMachiningSize, SetBackdrillMode, SetBottomBackdrillLayer, SetBottomBackdrillSize, SetChamferPositions, SetChamferRectRatio, SetCustomShapeInZoneOpt, SetDelta, SetDirty, SetDrillShape, SetDrillSizeX, SetDrillSizeY, SetFPRelativeOrientation, SetFrontPostMachining, SetFrontPostMachiningAngle, SetFrontPostMachiningDepth, SetFrontPostMachiningMode, SetFrontPostMachiningSize, SetFrontRoundRectRadiusRatio, SetFrontRoundRectRadiusSize, SetFrontShape, SetKeepTopBottom, SetOffset, SetPadToDieDelay, SetPadToDieLength, SetPadstack, SetPrimaryDrillCapped, SetPrimaryDrillCappedFlag, SetPrimaryDrillFilled, SetPrimaryDrillFilledFlag, SetRemoveUnconnected, SetRoundRectCornerRadius, SetRoundRectRadiusRatio, SetSecondaryDrillEndLayer, SetSecondaryDrillSizeX, SetSecondaryDrillSizeY, SetSecondaryDrillStartLayer, SetSizeX, SetSizeY, SetSubRatsnest, SetTertiaryDrillEndLayer, SetTertiaryDrillSizeX, SetTertiaryDrillSizeY, SetTertiaryDrillStartLayer, SetThermalGap, SetThermalSpokeAngle, SetThermalSpokeAngleDegrees, SetTopBackdrillLayer, SetTopBackdrillSize, SetZoneLayerOverride, ShapePos, SharesNetTieGroup, ShowLegacyPadShape, ShowPadShape, SwapShapePositions, TransformHoleToPolygon, TransformShapeToPolygon, UnplatedHoleMask, ViewGetLOD |
| PADS | 9 | 22 | assign, begin, end, erase, get_allocator, iterator, pop_back, pop_front, push_front, rbegin, rend, resize, swap |
| PADSTACK | 6 | 85 | ALL_LAYERS, AddPrimitive, AnchorShape, AppendPrimitives, BackOuterLayers, BackPostMachining, ChamferPositions, ChamferRatio, ClearPrimitives, Clearance, Compare, CopperLayer, CustomName, CustomShapeInZoneMode, DefaultThermalSpokeAngleForShape, Deserialize, Drill, DrillShape, EffectiveLayerFor, EndLayer, FlipLayers, ForEachUniqueLayer, FrontOuterLayers, FrontPostMachining, GetBackdrillEndLayer, GetBackdrillMode, GetBackdrillSize, GetOrientation, HasExplicitDefinitionForLayer, INNER_LAYERS, IsCapped, IsCovered, IsFilled, IsPlugged, IsTented, Name, Offset, Primitives, RelevantShapeLayers, ReplacePrimitives, RoundRectRadius, RoundRectRadiusRatio, SecondaryDrill, Serialize, SetAnchorShape, SetBackdrillEndLayer, SetBackdrillMode, SetBackdrillSize, SetChamferPositions, SetChamferRatio, SetCustomName, SetCustomShapeInZoneMode, SetDrillShape, SetLayerSet, SetMode, SetOrientation, SetRoundRectRadius, SetRoundRectRadiusRatio, SetShape, SetSize, SetThermalSpokeAngle, SetUnconnectedLayerMode, Shape, Similarity, Size, SolderMaskMargin, SolderPasteMargin, SolderPasteMarginRatio, StartLayer, TYPE_MOUNTING, TYPE_NORMAL, TYPE_VIA, TertiaryDrill, ThermalGap, ThermalSpokeAngle, ThermalSpokeWidth, TrapezoidDeltaSize, UniqueLayers, ZoneConnection |
| PADS_VEC | 22 | 22 |  |
| PCB_ARC | 9 | 14 | Deserialize, HitTest, IsCCW, IsDegenerated, Serialize |
| PCB_BARCODE | 2 | 50 | AssembleBarcode, Compare, ComputeBarcode, ComputeTextPoly, Deserialize, GetAngle, GetBoundingHull, GetEffectiveShape, GetErrorCorrection, GetHeight, GetKind, GetLastError, GetMargin, GetMarginX, GetMarginY, GetOrientation, GetPolyShape, GetShowText, GetShownText, GetSymbolPoly, GetText, GetTextPoly, GetTextSize, GetWidth, HitTest, KeepSquare, Serialize, SetBarcodeErrorCorrection, SetBarcodeHeight, SetBarcodeKind, SetBarcodeText, SetBarcodeWidth, SetErrorCorrection, SetHeight, SetKind, SetMargin, SetMarginX, SetMarginY, SetOrientation, SetRect, SetShowText, SetText, SetTextSize, SetWidth, Text, TransformShapeToPolygon, ViewGetLOD, swapData |
| PCB_DIMENSION_BASE | 49 | 61 | ChangeTextAngleDegrees, Deserialize, GetEffectiveShape, GetShapes, GetTextAngleDegreesProp, HitTest, Serialize, SetAutoUnits, SetMeasuredValue, SetUnits, TransformShapeToPolygon, UpdateUnits |
| PCB_DIM_ALIGNED | 6 | 14 | ChangeExtensionHeight, ChangeHeight, Deserialize, GetAngle, GetCrossbarEnd, GetCrossbarStart, Serialize, UpdateHeight |
| PCB_DIM_CENTER | 2 | 4 | Deserialize, Serialize |
| PCB_DIM_LEADER | 2 | 7 | ChangeTextBorder, Deserialize, GetTextBorder, Serialize, SetTextBorder |
| PCB_DIM_ORTHOGONAL | 2 | 8 | DIR_HORIZONTAL, DIR_VERTICAL, Deserialize, GetOrientation, Serialize, SetOrientation |
| PCB_DIM_RADIAL | 2 | 8 | ChangeLeaderLength, Deserialize, GetKnee, GetLeaderLength, Serialize, SetLeaderLength |
| PCB_FIELD | 9 | 19 | CloneField, Deserialize, GetCanonicalName, GetOrdinal, HasHypertext, IsComponentClass, Serialize, SetName, SetOrdinal, ViewGetLOD |
| PCB_FIELDS | 22 | 22 |  |
| PCB_FIELD_VEC | 22 | 22 |  |
| PCB_GROUP | 5 | 14 | DeepClone, DeepDuplicate, Deserialize, GetEffectiveShape, HitTest, Serialize, TopLevelGroup, ViewGetLOD, WithinScope |
| PCB_IO | 0 | 23 | class absent |
| PCB_IO_KICAD_SEXPR | 0 | 20 | class absent |
| PCB_IO_MGR | 0 | 28 | class absent |
| PCB_MARKER | 0 | 11 | class absent |
| PCB_PLOT_PARAMS | 95 | 104 | ColorSettings, Format, Parse, SetColorSettings, m_PDFBackFPPropertyPopups, m_PDFBackgroundColor, m_PDFFrontFPPropertyPopups, m_PDFMetadata, m_PDFSingle |
| PCB_POINTS | 22 | 22 |  |
| PCB_REFERENCE_IMAGE | 2 | 8 | Deserialize, GetEffectiveShape, GetReferenceImage, HitTest, Serialize, ViewGetLOD |
| PCB_SHAPE | 8 | 20 | Deserialize, GetCorners, GetEffectiveShape, HitTest, Scale, Serialize, SetHasSolderMask, SetIsProxyItem, SetLocalSolderMaskMargin, TransformShapeToPolySet, TransformShapeToPolygon, ViewGetLOD |
| PCB_TABLE | 0 | 57 | class absent |
| PCB_TARGET | 0 | 11 | class absent |
| PCB_TEXT | 4 | 15 | Deserialize, GetEffectiveShape, GetKnockoutCache, HitTest, KeepUpright, Serialize, ShowSyntaxHelp, TextHitTest, TransformShapeToPolygon, TransformTextToPolySet, ViewGetLOD |
| PCB_TEXTBOX | 4 | 25 | Deserialize, GetBorderWidth, GetEffectiveShape, GetLegacyTextMargin, GetMarginBottom, GetMarginLeft, GetMarginRight, GetMarginTop, GetMinSize, HitTest, IsBorderEnabled, Serialize, SetBorderEnabled, SetBorderWidth, SetMarginBottom, SetMarginLeft, SetMarginRight, SetMarginTop, TransformShapeToPolygon, TransformTextToPolySet, ViewGetLOD |
| PCB_TRACK | 24 | 34 | ApproxCollinear, Deserialize, GetEndPoint, GetWidthConstraint, HitTest, Serialize, SetHasSolderMask, SetLocalSolderMaskMargin, TransformShapeToPolygon, ViewGetLOD |
| PCB_VIA | 65 | 132 | ClearSecondaryDrillSize, ClearTertiaryDrillSize, ClearZoneLayerOverrides, ConditionallyFlashed, Deserialize, FlashLayer, GetBackPostMachining, GetDrillConstraint, GetFrontPostMachining, GetMinAnnulus, GetOutermostConnectedLayers, GetPostMachiningKnockout, GetPrimaryDrillCapped, GetPrimaryDrillFilled, GetWidthConstraint, GetZoneLayerOverride, HasValidLayerPair, HitTest, IsBackdrilledOrPostMachined, LayerPair, Padstack, SanitizeLayers, Serialize, SetBackCoveringMode, SetBackPluggingMode, SetBackPostMachining, SetBackPostMachiningAngle, SetBackPostMachiningDepth, SetBackPostMachiningMode, SetBackPostMachiningSize, SetBackTentingMode, SetBackdrillMode, SetBottomBackdrillLayer, SetBottomBackdrillSize, SetBottomLayer, SetCappingMode, SetDrillDefault, SetFillingMode, SetFrontCoveringMode, SetFrontPluggingMode, SetFrontPostMachining, SetFrontPostMachiningAngle, SetFrontPostMachiningDepth, SetFrontPostMachiningMode, SetFrontPostMachiningSize, SetFrontTentingMode, SetFrontWidth, SetIsFree, SetIsNotFree, SetKeepStartEnd, SetLayerPair, SetPadstack, SetPrimaryDrillCapped, SetPrimaryDrillCappedFlag, SetPrimaryDrillFilled, SetPrimaryDrillFilledFlag, SetRemoveUnconnected, SetSecondaryDrillEndLayer, SetSecondaryDrillStartLayer, SetTertiaryDrillEndLayer, SetTertiaryDrillStartLayer, SetTopBackdrillLayer, SetTopBackdrillSize, SetTopLayer, SetZoneLayerOverride, ValidateViaParameters, ViewGetLOD |
| PLACE_FILE_EXPORTER | 7 | 7 |  |
| PLOTTER | 0 | 74 | class absent |
| PLOT_CONTROLLER | 13 | 13 |  |
| PLOT_PARAMS | 2 | 2 |  |
| PRETTIFIED_FILE_OUTPUTFORMATTER | 0 | 0 | class absent |
| PTR_LAYER_CACHE_KEY | 2 | 2 |  |
| PTR_PTR_CACHE_KEY | 2 | 2 |  |
| PTR_PTR_LAYER_CACHE_KEY | 3 | 3 |  |
| PYTHON_ACTION_PLUGINS | 2 | 2 |  |
| PYTHON_FOOTPRINT_WIZARD_LIST | 2 | 2 |  |
| RN_DYNAMIC_LINE | 3 | 3 |  |
| SEG | 29 | 33 | A, B, CanonicalCoefs, NearestPoints |
| SETTINGS_MANAGER | 1 | 41 | AddNewColorSettings, BackupProject, ClearFileHistory, FlushAndRelease, GetAutosaveRootForProject, GetBackupRootForProject, GetColorSettings, GetColorSettingsList, GetColorSettingsPath, GetCommonSettings, GetLocalHistoryDirForPath, GetLocalHistoryDirForProject, GetMigratedColorSettings, GetOpenProjects, GetPathForSettingsFile, GetPreviousVersionPaths, GetProject, GetProjectBackupsPath, GetProjectForPath, GetSettingsVersion, GetToolbarSettingsPath, IsOK, IsProjectOpen, IsProjectOpenNotDummy, IsSettingsPathValid, Load, LoadProject, MigrateFromPreviousVersion, Prj, ReloadColorSettings, ResetToDefaults, Save, SaveColorSettings, SaveProject, SaveProjectAs, SaveProjectCopy, SetKiway, SettingsDirectoryValid, TriggerBackupIfNeeded, UnloadProject |
| SHAPE | 22 | 22 |  |
| SHAPE_ARC | 0 | 26 | class absent |
| SHAPE_BASE | 5 | 5 |  |
| SHAPE_CIRCLE | 9 | 9 |  |
| SHAPE_COMPOUND | 8 | 12 | AddShape, Empty, Shapes, UniqueSubshape |
| SHAPE_LINE_CHAIN | 10 | 61 | Arc, ArcCount, ArcIndex, Area, CArcs, CLastPoint, CPoints, CSegment, CShapes, CheckClearance, ClearArcs, ClosestPoints, ClosestSegments, ClosestSegmentsFast, CompareGeometry, Find, FindSegment, GenerateBBoxCache, Insert, Intersect, Intersects, IsArcEnd, IsArcSegment, IsArcStart, IsPtOnArc, IsSharedPt, Length, Mirror, NearestPoint, NearestSegment, NextShape, OffsetLine, PathLength, PointAlong, Remove, RemoveDuplicatePoints, RemoveShape, Replace, ReservePoints, Reverse, Segment, SegmentCount, SelfIntersecting, SelfIntersectingWithArcs, SetPoint, ShapeCount, Simplify, Simplify2, Slice, Split, Width |
| SHAPE_LINE_CHAIN_BASE | 0 | 11 | class absent |
| SHAPE_POLY_SET | 14 | 95 | AddHole, AddOutline, AddPolygon, ArcCount, Area, BBoxFromCaches, BooleanAdd, BooleanIntersection, BooleanSubtract, BooleanXor, BuildBBoxCaches, BuildPolysetFromOrientedPaths, CHole, CIterate, CIterateSegments, CIterateSegmentsWithHoles, CIterateWithHoles, COutline, CPolygon, CPolygons, CVertex, CacheTriangulation, Chamfer, ChamferPolygon, ClearArcs, CloneDropTriangulation, CollideEdge, CollideVertex, Contains, Deflate, DeletePolygon, DeletePolygonAndTriangulationData, Fillet, FilletPolygon, Fracture, FullPointCount, GenerateHatchLines, GetArcs, GetGlobalIndex, GetHash, GetNeighbourIndexes, GetRelativeIndices, HasTouchingHoles, Inflate, InflateWithLinkedHoles, InsertVertex, IsPolygonSelfIntersecting, IsSelfIntersecting, IsTriangulationUpToDate, IsVertexInHole, Iterate, IterateFromVertexWithHoles, IterateSegments, IterateSegmentsWithHoles, IterateWithHoles, Mirror, NewHole, NormalizeAreaOutlines, OffsetLineChain, PointOnEdge, Polygon, RebuildHolesFromContours, RemoveAllContours, RemoveContour, RemoveNullSegments, RemoveOutline, RemoveVertex, Scale, SetVertex, Simplify, SimplifyOutlines, SquaredDistanceToPolygon, SquaredDistanceToSeg, Subset, TotalVertices, TriangulatedPolyCount, TriangulatedPolygon, Unfracture, UnitSet, UpdateTriangulationDataHash, VertexCount |
| SHAPE_RECT | 15 | 15 |  |
| SHAPE_SEGMENT | 11 | 11 |  |
| SHAPE_SIMPLE | 0 | 9 | class absent |
| STRINGSET | 19 | 19 |  |
| STRING_FORMATTER | 4 | 4 |  |
| STRING_LINE_READER | 0 | 0 |  |
| StructColors | 6 | 6 |  |
| SwigPyIterator | 9 | 9 |  |
| TEMPLATES | 6 | 6 |  |
| TEMPLATE_FIELDNAME | 3 | 5 | Format, Parse |
| TEXT_ATTRIBUTES | 11 | 17 | Compare, m_Color, m_Font, m_Hover, m_LineSpacing, m_StoredStrokeWidth |
| TEXT_ITEM_INFO | 3 | 3 |  |
| TITLE_BLOCK | 11 | 17 | Format, GetContextualTextVars, GetCurrentDate, GetCurrentTimeHHMMSS, GetCurrentTimeLocale, TextVarResolver |
| TRACKS | 9 | 22 | assign, begin, end, erase, get_allocator, iterator, pop_back, pop_front, push_front, rbegin, rend, resize, swap |
| TRACKS_VEC | 22 | 22 |  |
| UNITS_PROVIDER | 11 | 16 | GetOriginTransforms, GetUnitPair, MessageTextFromMinOptMax, OptionalValueFromString, StringFromOptionalValue |
| UTF8 | 17 | 17 |  |
| UTILS_BOX3D | 4 | 4 |  |
| UTILS_STEP_MODEL | 0 | 5 | class absent |
| VECTOR2I | 11 | 13 | x, y |
| VECTOR2I_EXTENDED_TYPE | 0 | 0 |  |
| VECTOR2L | 11 | 15 | ECOORD_MAX, ECOORD_MIN, x, y |
| VECTOR3D | 7 | 12 | ECOORD_MAX, ECOORD_MIN, x, y, z |
| VECTOR_FP_3DMODEL | 22 | 22 |  |
| VECTOR_SHAPEPTR | 22 | 22 |  |
| VECTOR_VECTOR2I | 22 | 22 |  |
| VIA_DIMENSION | 2 | 2 |  |
| VIA_DIMENSION_Vector | 22 | 22 |  |
| ZONE | 49 | 131 | AddPolygon, AppendCorner, BuildHashValue, BuildSmoothedPoly, CIterateWithHoles, CacheBoundingBox, CacheTriangulation, CalculateFilledArea, CalculateOutlineArea, Deserialize, GetEffectiveShape, GetFill, GetFillFlag, GetHashValue, GetHatchLines, GetInteractingZones, GetTeardropAreaType, HatchBorder, HigherPriority, HitTest, HitTestCutout, HitTestFilledArea, HitTestForCorner, HitTestForEdge, InitDataFromSrcInCopyCtor, IsIsland, Iterate, IterateWithHoles, LayerProperties, MoveEdge, NeedRefill, NewHole, Outline, RemoveAllContours, RemoveCutout, SameNet, Serialize, SetBorderDisplayStyle, SetBorderHatchPitch, SetCornerRadius, SetCornerSmoothingType, SetDoNotAllowFootprints, SetDoNotAllowPads, SetDoNotAllowTracks, SetDoNotAllowVias, SetDoNotAllowZoneFills, SetFillFlag, SetFillMode, SetFilledPolysList, SetHatchBorderAlgorithm, SetHatchGap, SetHatchHoleMinArea, SetHatchOrientation, SetHatchSmoothingLevel, SetHatchSmoothingValue, SetHatchStyle, SetHatchThickness, SetIsFilled, SetIsIsland, SetIsRuleArea, SetIslandRemovalMode, SetLayerProperties, SetLayerSetAndRemoveUnusedFills, SetLocalClearance, SetLocalFlags, SetMinIslandArea, SetMinThickness, SetNeedRefill, SetOutline, SetPadConnection, SetPlacementAreaEnabled, SetPlacementAreaSource, SetPlacementAreaSourceType, SetTeardropAreaType, SetThermalReliefGap, SetThermalReliefSpokeWidth, TransformShapeToPolygon, TransformSmoothedOutlineToPolygon, TransformSolidAreasShapesToPolygon, UnFill, UnHatchBorder, ViewGetLOD |
| ZONES | 22 | 22 |  |
| ZONE_FILLER | 3 | 4 | IsDebug |
| ZONE_LAYER_PROPERTIES | 1 | 1 |  |
| ZONE_SETTINGS | 34 | 57 | ExportSetting, SetupLayersList, m_BorderHatchPitch, m_FillMode, m_HatchBorderAlgorithm, m_HatchGap, m_HatchHoleMinArea, m_HatchOrientation, m_HatchSmoothingLevel, m_HatchSmoothingValue, m_HatchThickness, m_LayerProperties, m_Layers, m_Locked, m_Name, m_Netcode, m_TeardropType, m_ThermalReliefGap, m_ThermalReliefSpokeWidth, m_ZoneBorderDisplayStyle, m_ZoneClearance, m_ZoneMinThickness, m_ZonePriority |
| _SwigNonDynamicMeta | 0 | 0 |  |
| base_seqVect | 22 | 22 |  |
| cmp_drawings | 0 | 0 |  |
| cmp_pads | 0 | 0 |  |
| cmp_zones | 0 | 0 |  |
| intVector | 22 | 22 |  |
| netclasses_map | 25 | 25 |  |
| str_utf8_Map | 25 | 25 |  |
| string | 29 | 29 |  |
| wxPoint | 2 | 4 | x, y |
| wxPoint_Vector | 22 | 22 |  |
| wxRect | 4 | 15 | Get, GetPosition, SetHeight, SetPosition, SetWidth, SetX, SetY, height, width, x, y |
| wxSize | 5 | 8 | Scale, x, y |
| wxString | 0 | 0 |  |

Names of KiCad's `dir(pcbnew)` that the package lacks:
- classes (21): BOARD_ITEM_CONTAINER, BOARD_LISTENER, CN_DISJOINT_NET_ENTRY, CONNECTIVITY_DATA, DELETED_BOARD_ITEM, EDA_GROUP, FP_CACHE, FP_CACHE_ENTRY, MARKER_BASE, PCB_IO, PCB_IO_KICAD_SEXPR, PCB_IO_MGR, PCB_MARKER, PCB_TABLE, PCB_TARGET, PLOTTER, PRETTIFIED_FILE_OUTPUTFORMATTER, SHAPE_ARC, SHAPE_LINE_CHAIN_BASE, SHAPE_SIMPLE, UTILS_STEP_MODEL
- functions (29): EnsureFileDirectoryExists, ExportFootprintsToLibrary, ExportSpecctraDSN, ExportVRML, FocusOnItem, FootprintDelete, FootprintEnumerate, FootprintIsWritable, FootprintLibCreate, FootprintLibDelete, FootprintLoad, FootprintSave, GetColorSettings, GetFootprintLibraries, GetFootprints, GetPlatformGetBitnessName, GetPluginForPath, GetSettingsManager, GetVersionInfoData, ImportSpecctraSES, InvokeCopperZonesEditor, InvokeNonCopperZonesEditor, InvokeRuleAreaEditor, MessageTextFromMinOptMax, PlotDrawingSheet, ResolveTextVars, ResolveUriByEnvVars, SearchHelpFileFullPath, WriteDRCReport
- constants other than integers (0): 
- base classes that a present class lacks (7): BOARD lacks the base BOARD_ITEM_CONTAINER; FOOTPRINT lacks the base BOARD_ITEM_CONTAINER; LSEQ lacks the base base_seqVect; LSET lacks the base BASE_SET; PCB_GROUP lacks the base EDA_GROUP; PCB_TEXTBOX lacks the base PCB_SHAPE; SHAPE_LINE_CHAIN lacks the base SHAPE_LINE_CHAIN_BASE

coverage: classes 159 of 180, class members 2346 of 4077, functions 164 of 193, integers 870 of 870

Calls that open an assert dialog in KiCad (a modal wx dialog that freezes a headless Python; `calls.py` and `read_calls.py` hold none of them):
- `ActionPlugin.register() and ActionPlugin.deregister()`: headless, `action_plugin.cpp:163` asserts `PgmOrNull()` in `register_action()`; `calls.py` runs no registration and no plugin module that registers an action; `GetPluginPath()` needs `register()`, so it is not in the call list
- `PCB_VIA.GetWidth()`: called without a layer, `pcb_track.cpp:387` asserts `PCB_VIA::GetWidth called without a layer argument`; the call list uses `GetWidth(F_Cu)`
- `PCB_SHAPE.GetCorners() on a segment`: `pcb_shape.cpp:491` asserts `PCB_SHAPE::GetCorners: unimplemented for S_SEGMENT`; `read_calls.py` skips the member

Calls that the package does not provide, with the reason (each raises `NotImplementedError`):
- PLOT_CONTROLLER with a format other than Gerber: raises `NotImplementedError`: the package plots a Gerber layer through `kelvin pcb export gerbers`; PDF, SVG, DXF and PostScript need the other `pcb export` commands
- PLOT_CONTROLLER.PlotLayers with more than one layer, `GetPlotter()`: raise `NotImplementedError`: Gerber has one layer for each file; the package has no PLOTTER object
- GERBER_WRITER without `SetFormat`: KiCad writes 4.4 coordinates by default; `kelvin pcb export drill` writes 5 or 6 digits only; the package raises `NotImplementedError` until `SetFormat(5)` or `SetFormat(6)`
- EXCELLON_WRITER and GERBER_WRITER with an offset other than zero: raise `NotImplementedError`: the export command knows the absolute and the plot origin only
