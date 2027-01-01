#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Fresh synthetic contract checks. No engine output is generated or qualified."""
import base64
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys
import check

ROOT = Path(__file__).resolve().parent


def raw(value):
    return json.dumps(value, ensure_ascii=True).encode('utf-8')


def run():
    cases = []
    parse = json.loads((ROOT / 'cases/parse.json').read_text())
    negotiate = json.loads((ROOT / 'cases/negotiate.json').read_text())
    def request(name, value, code=None):
        cases.append((name, check.validate_request, value if isinstance(value, bytes) else raw(value), code))
    request('parse-unicode', parse)
    request('parse-latex', {**parse, 'format': 'latex', 'source': 'x + 1'})
    request('parse-typst', {**parse, 'format': 'typst', 'source': 'x^2'})
    request('parse-format-unknown', {**parse, 'format': 'asciimath'}, 'INVALID_REQUEST')
    request('negotiate-envelope', negotiate)
    request('unknown-schema', {**parse, 'schema_version': 2}, 'UNSUPPORTED_SCHEMA')
    request('bool-schema', {**parse, 'schema_version': True}, 'UNSUPPORTED_SCHEMA')
    request('unknown-abi', {**parse, 'abi_version': 0}, 'UNSUPPORTED_ABI')
    request('unknown-op', {**parse, 'op': 'other'}, 'INVALID_REQUEST')
    request('unknown-field', {**parse, 'extra': True}, 'INVALID_REQUEST')
    request('unknown-option', {**parse, 'options': {'dpi': 96}}, 'UNKNOWN_OPTION')
    request('missing-source', {k:v for k,v in parse.items() if k != 'source'}, 'INVALID_REQUEST')
    request('invalid-utf8', b'\xff', 'INVALID_UTF8')
    request('surrogate', b'{"schema_version":1,"abi_version":1,"op":"parse","format":"mathml","source":"\\ud800"}', 'INVALID_UTF8')
    request('duplicate-key', b'{"op":"parse","op":"render"}', 'INVALID_JSON')
    request('nonfinite', b'{"x":NaN}', 'INVALID_JSON')
    request('numeric-overflow', b'{"x":1e999}', 'INVALID_JSON')
    request('trailing-data', raw(parse) + b'x', 'INVALID_JSON')
    request('json-depth', b'['*33+b'0'+b']'*33, 'RESOURCE_LIMIT')
    request('size-limit', b' ' * (check.LIMITS['request_bytes']+1), 'RESOURCE_LIMIT')
    request('source-ceiling', {**parse,'source':'a'*65537}, 'RESOURCE_LIMIT')
    request('source-utf8-bytes', {**parse,'source':'α','options':{'limits':{'source_bytes':1}}}, 'RESOURCE_LIMIT')
    request('reduced-request-bytes', {**parse,'options':{'limits':{'request_bytes':1}}}, 'RESOURCE_LIMIT')
    request('reduced-json-depth', {**parse,'options':{'limits':{'json_depth':1}}}, 'RESOURCE_LIMIT')
    request('raised-hard-ceiling', {**parse,'options':{'limits':{'request_bytes':8388609}}}, 'INVALID_REQUEST')
    request('bool-bound', {**parse,'options':{'limits':{'source_bytes':True}}}, 'INVALID_REQUEST')
    request('font-size-huge-integer', {**parse,'options':{'font_size_px':10**400}}, 'INVALID_REQUEST')
    request('zero-font-size', {**parse,'options':{'font_size_px':0}}, 'INVALID_REQUEST')
    design={'version':1,'math_constants':{'fraction_rule_thickness':0.05,'axis_height':0.25},
            'spacing':{'scale':2.0},'canvas':{'padding_px':4,'background':None},'alt_text':'mathml'}
    request('design-envelope', {**parse,'options':{'design':design}})
    request('design-empty', {**parse,'options':{'design':{'version':1}}})
    request('design-null-background', {**parse,'options':{'design':{'version':1,'canvas':{'background':None}}}})
    request('design-version', {**parse,'options':{'design':{'version':2}}}, 'INVALID_REQUEST')
    request('design-missing-version', {**parse,'options':{'design':{}}}, 'INVALID_REQUEST')
    request('design-unknown-key', {**parse,'options':{'design':{'version':1,'other':1}}}, 'UNKNOWN_OPTION')
    request('design-unknown-constant', {**parse,'options':{'design':{'version':1,'math_constants':{'nope':1}}}}, 'INVALID_REQUEST')
    request('design-constant-range', {**parse,'options':{'design':{'version':1,'math_constants':{'axis_height':9}}}}, 'INVALID_REQUEST')
    request('design-spacing-profile', {**parse,'options':{'design':{'version':1,'spacing':{'profile':'iso-80000'}}}}, None)
    request('design-spacing-profile-unknown', {**parse,'options':{'design':{'version':1,'spacing':{'profile':'iso-90000'}}}}, 'INVALID_REQUEST')
    request('design-spacing-profile-type', {**parse,'options':{'design':{'version':1,'spacing':{'profile':1}}}}, 'INVALID_REQUEST')
    request('design-scale-zero', {**parse,'options':{'design':{'version':1,'spacing':{'scale':0}}}}, 'INVALID_REQUEST')
    request('design-scale-over', {**parse,'options':{'design':{'version':1,'spacing':{'scale':100.5}}}}, 'INVALID_REQUEST')
    request('design-padding-negative', {**parse,'options':{'design':{'version':1,'canvas':{'padding_px':-1}}}}, 'INVALID_REQUEST')
    request('design-background-word', {**parse,'options':{'design':{'version':1,'canvas':{'background':'red'}}}}, 'INVALID_REQUEST')
    request('design-alt-unknown-syntax', {**parse,'options':{'design':{'version':1,'alt_text':'tex'}}}, 'INVALID_REQUEST')
    request('design-explorer', {**parse,'options':{'design':{'version':1,'explorer':True}}})
    request('design-explorer-off', {**parse,'options':{'design':{'version':1,'explorer':False}}})
    request('design-explorer-type', {**parse,'options':{'design':{'version':1,'explorer':'yes'}}}, 'INVALID_REQUEST')
    request('design-profile', {**parse,'options':{'design':{'version':1,'profile':'mathjax'}}})
    request('design-profile-unknown', {**parse,'options':{'design':{'version':1,'profile':'tex'}}}, 'INVALID_REQUEST')
    request('design-profile-type', {**parse,'options':{'design':{'version':1,'profile':1}}}, 'INVALID_REQUEST')
    request('design-line-breaking', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{'width_px':320,'inline':True}}}})
    request('design-line-breaking-needs-profile', {**parse,'options':{'design':{'version':1,'line_breaking':{'width_px':320}}}}, 'INVALID_REQUEST')
    request('design-line-breaking-type', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':320}}}, 'INVALID_REQUEST')
    request('design-line-breaking-unknown-key', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{'width_px':320,'other':1}}}}, 'UNKNOWN_OPTION')
    request('design-line-breaking-missing-width', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{}}}}, 'INVALID_REQUEST')
    request('design-line-breaking-width-zero', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{'width_px':0}}}}, 'INVALID_REQUEST')
    request('design-line-breaking-width-range', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{'width_px':100001}}}}, 'INVALID_REQUEST')
    request('design-line-breaking-inline-type', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{'width_px':320,'inline':'yes'}}}}, 'INVALID_REQUEST')
    request('design-display-overflow', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{'width_px':320},'display_overflow':'scale'}}})
    request('design-display-overflow-default', {**parse,'options':{'design':{'version':1,'display_overflow':'overflow'}}})
    request('design-display-overflow-unknown', {**parse,'options':{'design':{'version':1,'profile':'mathjax','line_breaking':{'width_px':320},'display_overflow':'clip'}}}, 'INVALID_REQUEST')
    request('design-display-overflow-needs-profile', {**parse,'options':{'design':{'version':1,'display_overflow':'scale'}}}, 'INVALID_REQUEST')
    request('design-display-overflow-needs-width', {**parse,'options':{'design':{'version':1,'profile':'mathjax','display_overflow':'linebreak'}}}, 'INVALID_REQUEST')
    request('design-structures-envelope', {**parse,'options':{'design':{'version':1,'structures':{'big_operator':{'inline_limits':True}}}}})
    request('design-structures-unknown', {**parse,'options':{'design':{'version':1,'structures':{'radical':{}}}}}, 'UNKNOWN_OPTION')
    request('design-structures-not-bool', {**parse,'options':{'design':{'version':1,'structures':{'big_operator':{'inline_limits':'yes'}}}}}, 'INVALID_REQUEST')
    request('design-spacing-grid', {**parse,'options':{'design':{'version':1,'spacing':{'thin_mu':3.5,'medium_mu':4.5,'thick_mu':6}}}})
    request('design-spacing-class-range', {**parse,'options':{'design':{'version':1,'spacing':{'thick_mu':19}}}}, 'INVALID_REQUEST')
    request('design-spacing-class-unknown', {**parse,'options':{'design':{'version':1,'spacing':{'huge_mu':1}}}}, 'UNKNOWN_OPTION')
    request('design-typography-alias', {**parse,'options':{'design':{'version':1,'typography':{'axis_height_em':0.28}}}})
    request('design-typography-alias-conflict', {**parse,'options':{'design':{'version':1,'math_constants':{'axis_height':0.3},'typography':{'axis_height_em':0.28}}}}, 'INVALID_REQUEST')
    request('design-typography-reserved-capital', {**parse,'options':{'design':{'version':1,'typography':{'capital_height_em':0.66}}}}, 'NOT_IMPLEMENTED')
    request('design-typography-reserved-slant', {**parse,'options':{'design':{'version':1,'typography':{'italic_slant_deg':12}}}}, 'NOT_IMPLEMENTED')
    request('design-script-percent', {**parse,'options':{'design':{'version':1,'script_scale_percent':70,'script_script_scale_percent':50}}})
    request('design-script-percent-range', {**parse,'options':{'design':{'version':1,'script_scale_percent':101}}}, 'INVALID_REQUEST')
    request('design-alt-latex', {**parse,'options':{'design':{'version':1,'alt_text':'latex'}}})
    request('design-alt-speech', {**parse,'options':{'design':{'version':1,'alt_text':'speech'}}})
    request('design-alt-speech-ssml', {**parse,'options':{'design':{'version':1,'alt_text':'speech-ssml'}}})
    request('design-alt-ssml-unknown', {**parse,'options':{'design':{'version':1,'alt_text':'ssml'}}}, 'INVALID_REQUEST')
    request('design-bracket-envelope', {**parse,'options':{'design':{'version':1,'structures':{'bracket':{'extent':'symmetric','center_on_axis':True}}}}})
    request('design-bracket-bad-extent', {**parse,'options':{'design':{'version':1,'structures':{'bracket':{'extent':'axis'}}}}}, 'INVALID_REQUEST')
    request('design-bracket-not-bool', {**parse,'options':{'design':{'version':1,'structures':{'bracket':{'center_on_axis':'yes'}}}}}, 'INVALID_REQUEST')
    request('design-matrix-envelope', {**parse,'options':{'design':{'version':1,'structures':{'matrix':{'equal_row_heights':True,'gap_outside_columns':True,'cell_alignment':'left','row_gap_em':0.1}}}}})
    request('design-matrix-bad-align', {**parse,'options':{'design':{'version':1,'structures':{'matrix':{'cell_alignment':'middle'}}}}}, 'INVALID_REQUEST')
    request('design-matrix-bad-flag', {**parse,'options':{'design':{'version':1,'structures':{'matrix':{'equal_row_heights':1}}}}}, 'INVALID_REQUEST')
    request('design-matrix-gap-range', {**parse,'options':{'design':{'version':1,'structures':{'matrix':{'column_gap_em':9}}}}}, 'INVALID_REQUEST')
    request('design-stack-group-envelope', {**parse,'options':{'design':{'version':1,'structures':{'stack':{'tight_layout':True},'group':{'nudge_x_em':0.1,'nudge_y_em':-0.2}}}}})
    request('design-group-scale-reserved', {**parse,'options':{'design':{'version':1,'structures':{'group':{'adjustment_scale':1.5}}}}}, 'NOT_IMPLEMENTED')
    request('design-stack-not-bool', {**parse,'options':{'design':{'version':1,'structures':{'stack':{'tight_layout':1}}}}}, 'INVALID_REQUEST')
    request('design-group-nudge-range', {**parse,'options':{'design':{'version':1,'structures':{'group':{'nudge_x_em':9}}}}}, 'INVALID_REQUEST')
    request('design-big-operator-grow', {**parse,'options':{'design':{'version':1,'structures':{'big_operator':{'grow':False}}}}})
    request('design-big-operator-grow-not-bool', {**parse,'options':{'design':{'version':1,'structures':{'big_operator':{'grow':'no'}}}}}, 'INVALID_REQUEST')
    request('design-fraction-envelope', {**parse,'options':{'design':{'version':1,'structures':{'fraction':{'bar':False,'numerator_alignment':'left'}}}}})
    request('design-fraction-bad-alignment', {**parse,'options':{'design':{'version':1,'structures':{'fraction':{'denominator_alignment':'middle'}}}}}, 'INVALID_REQUEST')
    request('design-fraction-bad-bar', {**parse,'options':{'design':{'version':1,'structures':{'fraction':{'bar':'no'}}}}}, 'INVALID_REQUEST')
    request('design-scripts-envelope', {**parse,'options':{'design':{'version':1,'structures':{'scripts':{'italic_kerning':False,'align_outward':True}}}}})
    request('design-scripts-unknown-key', {**parse,'options':{'design':{'version':1,'structures':{'scripts':{'outward':True}}}}}, 'UNKNOWN_OPTION')
    request('design-scripts-not-bool', {**parse,'options':{'design':{'version':1,'structures':{'scripts':{'align_outward':1}}}}}, 'INVALID_REQUEST')
    font={'id':'fresh','sha256':hashlib.sha256(b'authored-invalid-font').hexdigest(),'bytes_base64':base64.b64encode(b'authored-invalid-font').decode(),'face_index':0}
    def withfont(**changes):
        return {**parse,'options':{'fonts':[{**font,**changes}],'fallback_order':['fresh']}}
    request('font-base64', withfont(bytes_base64='!!!!'), 'INVALID_FONT')
    request('font-empty', withfont(bytes_base64='',sha256=hashlib.sha256(b'').hexdigest()), 'INVALID_FONT')
    request('font-hash', withfont(sha256='0'*64), 'FONT_HASH_MISMATCH')
    request('font-byte-limit', {**withfont(),'options':{**withfont()['options'],'limits':{'font_bytes':1}}}, 'RESOURCE_LIMIT')
    request('font-total-limit', {**withfont(),'options':{**withfont()['options'],'limits':{'total_font_bytes':1}}}, 'RESOURCE_LIMIT')
    request('font-missing-order', {**withfont(),'options':{'fonts':[font]}}, 'INVALID_FONT')
    request('font-unknown-id', {**withfont(),'options':{'fonts':[font],'fallback_order':['other']}}, 'INVALID_FONT')
    request('font-duplicate-id', {**withfont(),'options':{'fonts':[font,font],'fallback_order':['fresh']}}, 'INVALID_FONT')
    identity={'origin':'synthetic-invalid-pin','revision':'0'*40,'schema_path':'not-a-real-schema.json','sha256':'0'*64}
    render={'schema_version':1,'abi_version':1,'op':'render','formula':{},'formula_contract':identity,'output':'png'}
    request('core-png-refusal', render, 'UNSUPPORTED_OUTPUT')
    request('render-missing-font', {**render,'output':'svg'}, 'MISSING_FONT')
    pinned=json.loads((ROOT/'pins.json').read_text())['formula']
    pinned_identity={key:pinned[key] for key in ('origin','revision','schema_path','sha256')}
    fonts=[font]
    fonts_option={'fonts':fonts,'fallback_order':['fresh']}
    request('render-unpinned-contract', {**render,'output':'svg','options':fonts_option}, 'UNSUPPORTED_CONTRACT')
    request('render-pinned-contract', {**render,'output':'svg','options':fonts_option,
                                       'formula_contract':pinned_identity})
    batch={'schema_version':1,'abi_version':1,'op':'batch','items':[
        {'op':'parse','format':'mathml','source':'<math/>'},
        {'op':'parse','format':'latex','source':'x + 1'}]}
    request('batch-parse-envelope', batch)
    request('batch-items-not-array', {**batch,'items':'x'}, 'INVALID_REQUEST')
    request('batch-item-unknown-op', {**batch,'items':[{'op':'negotiate'}]}, 'INVALID_REQUEST')
    request('batch-item-extra-field', {**batch,'items':[{'op':'parse','format':'mathml','source':'x','options':{}}]}, 'INVALID_REQUEST')
    request('batch-item-format-unknown', {**batch,'items':[{'op':'parse','format':'asciimath','source':'x'}]}, 'INVALID_REQUEST')
    request('batch-source-utf8-bytes', {**batch,'options':{'limits':{'source_bytes':1}},'items':[{'op':'parse','format':'latex','source':'x'},{'op':'parse','format':'latex','source':'α'}]}, 'RESOURCE_LIMIT')
    request('batch-items-limit', {**batch,'options':{'limits':{'batch_items':1}}}, 'RESOURCE_LIMIT')
    request('batch-items-ceiling', {**batch,'options':{'limits':{'batch_items':1025}}}, 'INVALID_REQUEST')
    request('batch-render-missing-font', {**batch,'items':[{'op':'render','formula':{},'formula_contract':identity,'output':'svg'}]}, 'MISSING_FONT')
    request('batch-render-png-refusal', {**batch,'items':[{'op':'render','formula':{},'formula_contract':identity,'output':'png'}]}, 'UNSUPPORTED_OUTPUT')
    transform={'schema_version':1,'abi_version':1,'op':'transform','format':'mathml','direction':'syntax_to_formula','input':{},'input_contract':identity,'output_contract':identity}
    request('syntax-pin-unresolved', transform, 'UNPINNED_CONTRACT')
    request('formula-pin-unresolved', {**transform,'direction':'formula_to_syntax'}, 'UNPINNED_CONTRACT')
    response=(ROOT/'cases/refusal.json').read_bytes()
    cases.append(('structured-refusal',check.validate_response,response,None))
    value=json.loads(response);value['result']={}
    cases.append(('ambiguous-response',check.validate_response,raw(value),'INVALID_REQUEST'))
    # The response shapes as the wire emits them, authored (never an engine run).
    geometry_model={'class':'Math::Formula','fields':{}}
    parsed_result={'model':geometry_model,'formula_contract':pinned_identity}
    # The render receipt names the SVG's hash, the engine, the faces drawn on
    # (the request's own id and proven hash) and the pinned contract.
    receipt={'svg_sha256':hashlib.sha256(b'<svg xmlns="http://www.w3.org/2000/svg"/>').hexdigest(),
             'engine_version':'0.0.0-authored','fonts':[{'id':'fresh','sha256':font['sha256'],'face_index':0}],
             'formula_contract':pinned_identity}
    svg_result={'svg':'<svg xmlns="http://www.w3.org/2000/svg"/>','receipt':receipt}
    capabilities={'kind':'capabilities','abi_versions':[1],'schema_versions':[1],
                  'implemented_operations':['negotiate','parse','render','batch'],'outputs':['svg'],
                  'formula_contract':pinned_identity,'syntax_contract':None,
                  'limits':{key:check.LIMITS[key] for key in check.LIMITS}}
    def result_case(name, result, code=None):
        envelope={'abi_version':1,'schema_version':1,'ok':True,'result':result}
        cases.append((name,check.validate_response,raw(envelope),code))
    def refusal_case(name, error, code=None):
        envelope={'abi_version':1,'schema_version':1,'ok':False,'error':error}
        cases.append((name,check.validate_response,raw(envelope),code))
    refusal={'code':'INVALID_SOURCE','message':'parse failed','path':'/source','stage':'contract'}
    result_case('capabilities-result',capabilities)
    result_case('parse-result',parsed_result)
    result_case('svg-result',svg_result)
    result_case('batch-result',{'items':[{'ok':True,'result':parsed_result},{'ok':False,'error':refusal},
                                         {'ok':True,'result':svg_result}]})
    result_case('capabilities-missing-limits',{k:v for k,v in capabilities.items() if k!='limits'},'INVALID_REQUEST')
    result_case('capabilities-transform-advertised',{**capabilities,'implemented_operations':['transform']},'INVALID_REQUEST')
    result_case('svg-with-metrics',{**svg_result,'metrics':{}},'INVALID_REQUEST')
    result_case('svg-without-receipt',{'svg':'<svg xmlns="http://www.w3.org/2000/svg"/>'},'INVALID_REQUEST')
    result_case('svg-receipt-uppercase-hash',{**svg_result,'receipt':{**receipt,'svg_sha256':receipt['svg_sha256'].upper()}},'INVALID_REQUEST')
    result_case('svg-receipt-no-fonts',{**svg_result,'receipt':{**receipt,'fonts':[]}},'INVALID_REQUEST')
    result_case('svg-receipt-font-with-bytes',{**svg_result,'receipt':{**receipt,'fonts':[{**receipt['fonts'][0],'bytes_base64':'AA=='}]}},'INVALID_REQUEST')
    result_case('svg-receipt-unknown-field',{**svg_result,'receipt':{**receipt,'hash':'0'*64}},'INVALID_REQUEST')
    wrong_identity={'origin':'x','revision':'0'*40,'schema_path':'x','sha256':'0'*64}
    result_case('parse-result-foreign-contract',{'model':geometry_model,'formula_contract':wrong_identity},'UNSUPPORTED_CONTRACT')
    result_case('svg-receipt-foreign-contract',{**svg_result,'receipt':{**receipt,'formula_contract':wrong_identity}},'UNSUPPORTED_CONTRACT')
    result_case('batch-item-receipt-foreign-contract',{'items':[{'ok':True,'result':{**svg_result,'receipt':{**receipt,'formula_contract':wrong_identity}}}]},'UNSUPPORTED_CONTRACT')
    result_case('batch-item-missing-result',{'items':[{'ok':True}]},'INVALID_REQUEST')
    result_case('batch-item-foreign-contract',{'items':[{'ok':True,'result':{'model':geometry_model,'formula_contract':wrong_identity}}]},'UNSUPPORTED_CONTRACT')
    result_case('legacy-svg-result',{'kind':'svg','media_type':'image/svg+xml','encoding':'utf-8','svg':'<svg/>','metrics':{},'fonts_used':[]},'INVALID_REQUEST')
    refusal_case('refusal-result',refusal)
    refusal_case('refusal-contract-mismatch',{**refusal,'code':'CONTRACT_MISMATCH'},'INVALID_REQUEST')
    refusal_case('refusal-layout-stage',{**refusal,'stage':'layout'},'INVALID_REQUEST')
    passed=0
    for name,fn,data,code in cases:
        try:
            fn(data)
            actual=None
        except check.Invalid as exc:
            actual=exc.code
        if actual != code:
            print(json.dumps({'case':name,'expected':code,'actual':actual}))
        else:
            passed += 1
    print(json.dumps({'checks':len(cases),'passed':passed,'failed':len(cases)-passed,'scope':'authored wire envelope and response-shape constraints; no engine execution'}))
    return int(passed != len(cases))


if __name__=='__main__':
    sys.exit(run())
