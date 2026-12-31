function roxy_bridge(request_file, response_file)
% ROXY_BRIDGE MATLAB-side entry point for the optional Roxy ARXML bridge.
% It speaks the JSON protocol defined in src/bridge/protocol.rs and only
% uses official AUTOSAR Blockset / Simulink APIs.

    response = struct();
    response.protocol_version = 1;
    response.request_id = '';
    response.status = 'failed';
    response.diagnostics = {};
    try
        request = jsondecode(fileread(request_file));
        if isfield(request, 'request_id') && ~isempty(request.request_id)
            response.request_id = char(request.request_id);
        end
        if ~isfield(request, 'protocol_version') || request.protocol_version ~= 1
            response.diagnostics{end+1} = make_diag('RXB-0003', 'error', ...
                'MATLAB Bridge protocol version mismatch.', '', ...
                'Use a roxy build and roxy_bridge.m with the same protocol version.');
            write_response(response_file, response);
            return;
        end
        command = request.command;
        if ~isfield(command, 'kind')
            response.diagnostics{end+1} = make_diag('RXB-0005', 'error', ...
                'MATLAB Bridge request has no command kind.', '', '');
            write_response(response_file, response);
            return;
        end
        kind = char(command.kind);
        env = probe_environment();
        response.environment = env;
        if ~strcmp(kind, 'probe_environment')
            [env_ok, env_message] = environment_ready(env);
            if ~env_ok
                response.status = 'unsupported';
                response.diagnostics{end+1} = make_diag('RXB-1001', 'error', ...
                    env_message, '', ...
                    'Install Simulink, AUTOSAR Blockset and a valid license, or use the core ARXML tools offline.');
                write_response(response_file, response);
                return;
            end
        end
        switch kind
            case 'probe_environment'
                response.status = 'ok';
            case 'import_component'
                response = handle_import(request, command, env, response);
            case 'import_composition'
                response = handle_import_composition(request, command, env, response);
            case 'read_model'
                response = handle_read(command, response);
            case 'preview_update'
                response = handle_preview(command, response);
            case 'apply_update'
                response = handle_apply(command, response);
            case 'update_properties'
                response = handle_update_properties(command, response);
            otherwise
                response.status = 'failed';
                response.diagnostics{end+1} = make_diag('RXB-0005', 'error', ...
                    ['Unknown MATLAB Bridge command kind: ' kind], '', '');
        end
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-9000', 'error', ...
            getReport(err, 'basic'), '', ...
            'Inspect the MATLAB output and the bridge workspace files.');
    end
    write_response(response_file, response);
end

function response = handle_import(request, command, env, response)
    arxml_path = require_field(command, 'arxml_path');
    model_path = require_field(command, 'model_path');
    component = optional_field(command, 'component');
    if isempty(arxml_path) || isempty(model_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1002', 'error', ...
            'ImportComponent needs an ARXML path and a model path.', '', '');
        return;
    end
    if exist(arxml_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['ARXML file does not exist: ' arxml_path], arxml_path, '');
        return;
    end
    if exist(model_path, 'file') ~= 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1004', 'error', ...
            ['Model already exists: ' model_path], model_path, ...
            'Use PreviewUpdate and ApplyUpdate to change an existing model.');
        return;
    end
    model_dir = fileparts(model_path);
    if isempty(model_dir)
        model_dir = pwd;
    end
    if exist(model_dir, 'dir') ~= 7
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1005', 'error', ...
            ['Model directory does not exist: ' model_dir], model_dir, '');
        return;
    end
    old_dir = pwd;
    cleanup = onCleanup(@() cd(old_dir));
    cd(model_dir);
    addpath(model_dir);
    cleanup_path = onCleanup(@() rmpath(model_dir));
    [~, model_stem] = fileparts(model_path);
    dictionary_path = fullfile(model_dir, [model_stem '_types.sldd']);
    if exist(dictionary_path, 'file') == 0
        try
            dictionary = Simulink.data.dictionary.create(dictionary_path);
            close(dictionary);
        catch err
            response.status = 'failed';
            response.diagnostics{end+1} = make_diag('RXB-1014', 'error', ...
                ['Could not create the data dictionary: ' getReport(err, 'basic')], ...
                dictionary_path, '');
            return;
        end
    end
    imp = arxml.importer(arxml_path);
    names = imp.getComponentNames();
    if isempty(names)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1010', 'error', ...
            ['No AUTOSAR software component was found in ' arxml_path], arxml_path, '');
        return;
    end
    [component_path, ok, message] = select_component(names, component, model_path);
    if ~ok
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1011', 'error', message, arxml_path, ...
            'Specify the component path or use a model file named after the component.');
        return;
    end
    try
        [model_handle, created] = createComponentAsModel(imp, component_path, ...
            'ModelPeriodicRunnablesAs', 'FunctionCallSubsystem', ...
            'UseValueTypes', true, 'DataDictionary', dictionary_path, ...
            'OpenModel', false);
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1012', 'error', ...
            ['createComponentAsModel failed: ' getReport(err, 'basic')], ...
            component_path, '');
        return;
    end
    if ~created
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1012', 'error', ...
            'createComponentAsModel reported failure.', component_path, '');
        return;
    end
    model_name = char(get_param(model_handle, 'Name'));
    try
        save_system(model_name, model_path);
        [dictionary_ok, dictionary_message] = save_dictionary(dictionary_path);
        if ~dictionary_ok
            error('roxy:bridge:dictionary', '%s', dictionary_message);
        end
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1013', 'error', ...
            ['Could not save the new model: ' getReport(err, 'basic')], model_path, '');
        close_system(model_name, 0);
        return;
    end
    try
        close_system(model_name, 0);
    catch
    end
    loaded_name = model_name;
    try
        loaded_handle = load_system(model_path);
        loaded_name = char(get_param(loaded_handle, 'Name'));
    catch
    end
    snapshot = read_model_snapshot(loaded_name, model_path);
    payload = struct();
    payload.component_path = char(component_path);
    payload.model_name = loaded_name;
    payload.model_path = char(model_path);
    payload.model_state = snapshot;
    response.payload = payload;
    response.status = 'ok';
    if isfield(env, 'license_ok') && ~env.license_ok
        response.status = 'unsupported';
    end
    try
        close_system(loaded_name, 0);
    catch
    end
end

function response = handle_import_composition(request, command, env, response)
    arxml_path = require_field(command, 'arxml_path');
    model_path = require_field(command, 'model_path');
    composition = optional_field(command, 'composition');
    if isempty(arxml_path) || isempty(model_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1002', 'error', ...
            'ImportComposition needs an ARXML path and a model path.', '', '');
        return;
    end
    if isempty(composition)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1011', 'error', ...
            'ImportComposition needs an AUTOSAR composition path.', arxml_path, ...
            'Specify --composition <package/CompositionName>.');
        return;
    end
    if exist(arxml_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['ARXML file does not exist: ' arxml_path], arxml_path, '');
        return;
    end
    if exist(model_path, 'file') ~= 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1004', 'error', ...
            ['Model already exists: ' model_path], model_path, ...
            'Use PreviewUpdate and ApplyUpdate to change an existing model.');
        return;
    end
    model_dir = fileparts(model_path);
    if isempty(model_dir)
        model_dir = pwd;
    end
    if exist(model_dir, 'dir') ~= 7
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1005', 'error', ...
            ['Model directory does not exist: ' model_dir], model_dir, '');
        return;
    end
    old_dir = pwd;
    cleanup = onCleanup(@() cd(old_dir));
    cd(model_dir);
    addpath(model_dir);
    cleanup_path = onCleanup(@() rmpath(model_dir));
    try
        imp = arxml.importer(arxml_path);
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1002', 'error', ...
            ['Could not read ARXML: ' getReport(err, 'basic')], arxml_path, '');
        return;
    end
    existing_models = {};
    component_names = imp.getComponentNames();
    for i = 1:numel(component_names)
        stem = last_segment(component_names{i});
        if exist(fullfile(model_dir, [stem '.slx']), 'file') ~= 0
            existing_models{end+1} = stem;
        end
    end
    [~, model_stem] = fileparts(model_path);
    dictionary_path = fullfile(model_dir, [model_stem '_types.sldd']);
    used_dictionary = false;
    if isempty(existing_models)
        if exist(dictionary_path, 'file') == 0
            try
                dictionary = Simulink.data.dictionary.create(dictionary_path);
                close(dictionary);
            catch err
                response.status = 'failed';
                response.diagnostics{end+1} = make_diag('RXB-1014', 'error', ...
                    ['Could not create the data dictionary: ' getReport(err, 'basic')], ...
                    dictionary_path, '');
                return;
            end
        end
        used_dictionary = true;
    end
    try
        if isempty(existing_models)
            [model_handle, created] = createCompositionAsModel(imp, composition, ...
                'ModelPeriodicRunnablesAs', 'FunctionCallSubsystem', ...
                'UseValueTypes', true, 'DataDictionary', dictionary_path, ...
                'OpenModel', false);
        else
            [model_handle, created] = createCompositionAsModel(imp, composition, ...
                'ComponentModels', existing_models, ...
                'ModelPeriodicRunnablesAs', 'FunctionCallSubsystem', ...
                'OpenModel', false);
        end
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1012', 'error', ...
            ['createCompositionAsModel failed: ' getReport(err, 'basic')], ...
            composition, ...
            'Verify the composition path and DATA-TYPE-MAP entries for every application data type.');
        return;
    end
    if ~created
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1012', 'error', ...
            'createCompositionAsModel reported failure.', composition, '');
        return;
    end
    model_name = char(get_param(model_handle, 'Name'));
    try
        save_system(model_name, model_path);
        if used_dictionary
            [dictionary_ok, dictionary_message] = save_dictionary(dictionary_path);
            if ~dictionary_ok
                error('roxy:bridge:dictionary', '%s', dictionary_message);
            end
        end
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1013', 'error', ...
            ['Could not save the new composition model: ' getReport(err, 'basic')], ...
            model_path, '');
        try
            close_system(model_name, 0);
        catch
        end
        return;
    end
    try
        close_system(model_name, 0);
    catch
    end
    loaded_name = model_name;
    try
        loaded_handle = load_system(model_path);
        loaded_name = char(get_param(loaded_handle, 'Name'));
    catch
    end
    snapshot = read_model_snapshot(loaded_name, model_path);
    payload = struct();
    payload.component_path = char(composition);
    payload.model_name = loaded_name;
    payload.model_path = char(model_path);
    payload.model_state = snapshot;
    payload.composition_import = true;
    response.payload = payload;
    response.status = 'ok';
    if isfield(env, 'license_ok') && ~env.license_ok
        response.status = 'unsupported';
    end
    try
        close_system(loaded_name, 0);
    catch
    end
end

function response = handle_update_properties(command, response)
    arxml_path = require_field(command, 'arxml_path');
    model_path = require_field(command, 'model_path');
    backup_path = require_field(command, 'backup_path');
    root_path_value = optional_field(command, 'root_path');
    category = optional_field(command, 'category');
    package = optional_field(command, 'package');
    if isempty(arxml_path) || isempty(model_path) || isempty(backup_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1030', 'error', ...
            'UpdateProperties needs an ARXML path, model path and backup path.', '', '');
        return;
    end
    if exist(arxml_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['ARXML file does not exist: ' arxml_path], arxml_path, '');
        return;
    end
    if exist(model_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['Model file does not exist: ' model_path], model_path, '');
        return;
    end
    if same_path(arxml_path, model_path) || same_path(backup_path, model_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1031', 'error', ...
            'The backup path must differ from the model path.', backup_path, '');
        return;
    end
    model_dir = fileparts(model_path);
    if isempty(model_dir)
        model_dir = pwd;
    end
    old_dir = pwd;
    cleanup = onCleanup(@() cd(old_dir));
    cd(model_dir);
    try
        model_handle = load_system(model_path);
        model_name = char(get_param(model_handle, 'Name'));
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1021', 'error', ...
            ['Could not load model: ' getReport(err, 'basic')], model_path, '');
        return;
    end
    backup_dir = fileparts(backup_path);
    if ~isempty(backup_dir) && exist(backup_dir, 'dir') ~= 7
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1033', 'error', ...
            ['Backup directory does not exist: ' backup_dir], backup_path, '');
        return;
    end
    try
        [copied, copy_message] = copyfile(model_path, backup_path);
    catch err
        copied = false;
        copy_message = getReport(err, 'basic');
    end
    if ~copied
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1034', 'error', ...
            ['Could not write the model backup: ' char(string(copy_message))], ...
            backup_path, 'Check permissions and free disk space.');
        return;
    end
    snapshot_before = read_model_snapshot(model_name, model_path);
    try
        imp = arxml.importer(arxml_path);
        args = {'OpenReport', 'off'};
        if ~isempty(root_path_value)
            args = [args, {'RootPath', {root_path_value}}];
        end
        if ~isempty(category)
            args = [args, {'Category', {category}}];
        end
        if ~isempty(package)
            args = [args, {'Package', {package}}];
        end
        updateAUTOSARProperties(imp, model_name, args{:});
        save_system(model_name, model_path);
        dictionary_path = '';
        try
            dictionary_path = char(get_param(model_name, 'DataDictionary'));
        catch
        end
        if ~isempty(dictionary_path)
            if exist(dictionary_path, 'file') == 0
                dictionary_path = fullfile(model_dir, dictionary_path);
            end
            [dictionary_ok, dictionary_message] = save_dictionary(dictionary_path);
            if ~dictionary_ok
                error('roxy:bridge:dictionary', '%s', dictionary_message);
            end
        end
    catch err
        detail = getReport(err, 'basic');
        try
            close_system(model_name, 0);
        catch
        end
        try
            copyfile(backup_path, model_path);
        catch
        end
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1035', 'error', ...
            ['updateAUTOSARProperties failed; the original model was restored from backup: ' detail], ...
            model_path, 'Inspect the ARXML, AUTOSAR property paths and update report.');
        return;
    end
    snapshot_after = read_model_snapshot(model_name, model_path);
    payload = struct();
    payload.model_state_before = snapshot_before;
    payload.model_state_after = snapshot_after;
    payload.backup_path = char(backup_path);
    payload.model_path = char(model_path);
    payload.root_path = char(root_path_value);
    payload.category = char(category);
    payload.package = char(package);
    payload.updated = true;
    response.payload = payload;
    response.status = 'ok';
    close_system(model_name, 0);
end

function response = handle_read(command, response)
    model_path = require_field(command, 'model_path');
    if isempty(model_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1020', 'error', ...
            'ReadModel needs a model path.', '', '');
        return;
    end
    if exist(model_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['Model file does not exist: ' model_path], model_path, '');
        return;
    end
    model_dir = fileparts(model_path);
    if isempty(model_dir)
        model_dir = pwd;
    end
    old_dir = pwd;
    cleanup = onCleanup(@() cd(old_dir));
    cd(model_dir);
    try
        model_handle = load_system(model_path);
        model_name = char(get_param(model_handle, 'Name'));
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1021', 'error', ...
            ['Could not load model: ' getReport(err, 'basic')], model_path, '');
        return;
    end
    snapshot = read_model_snapshot(model_name, model_path);
    response.payload = snapshot;
    if has_validation_errors(snapshot)
        response.status = 'needs_review';
        response.diagnostics{end+1} = make_diag('RXB-2002', 'warning', ...
            'The model has AUTOSAR validation findings.', model_path, ...
            'Review the validation entries in the payload.');
    else
        response.status = 'ok';
    end
end

function response = handle_preview(command, response)
    arxml_path = require_field(command, 'arxml_path');
    model_path = require_field(command, 'model_path');
    if isempty(arxml_path) || isempty(model_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1030', 'error', ...
            'PreviewUpdate needs an ARXML path and a model path.', '', '');
        return;
    end
    if exist(arxml_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['ARXML file does not exist: ' arxml_path], arxml_path, '');
        return;
    end
    if exist(model_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['Model file does not exist: ' model_path], model_path, '');
        return;
    end
    model_dir = fileparts(model_path);
    if isempty(model_dir)
        model_dir = pwd;
    end
    old_dir = pwd;
    cleanup = onCleanup(@() cd(old_dir));
    cd(model_dir);
    try
        model_handle = load_system(model_path);
        model_name = char(get_param(model_handle, 'Name'));
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1021', 'error', ...
            ['Could not load model: ' getReport(err, 'basic')], model_path, '');
        return;
    end
    snapshot = read_model_snapshot(model_name, model_path);
    component_path = '';
    if isfield(snapshot, 'component_path')
        component_path = char(snapshot.component_path);
    end
    token = preview_token(arxml_path, model_path, component_path);
    payload = struct();
    payload.model_state = snapshot;
    payload.preview_token = token;
    payload.arxml_hash = sha256_file(arxml_path);
    payload.model_hash = sha256_file(model_path);
    response.payload = payload;
    if has_validation_errors(snapshot)
        response.status = 'needs_review';
        response.diagnostics{end+1} = make_diag('RXB-2002', 'warning', ...
            'The model has AUTOSAR validation findings.', model_path, ...
            'Review the validation entries in the preview payload.');
    else
        response.status = 'ok';
    end
end

function response = handle_apply(command, response)
    arxml_path = require_field(command, 'arxml_path');
    model_path = require_field(command, 'model_path');
    preview_token_value = require_field(command, 'preview_token');
    backup_path = require_field(command, 'backup_path');
    if isempty(arxml_path) || isempty(model_path) || isempty(preview_token_value) || isempty(backup_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1030', 'error', ...
            'ApplyUpdate needs an ARXML path, model path, preview token and backup path.', '', '');
        return;
    end
    if exist(arxml_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['ARXML file does not exist: ' arxml_path], arxml_path, '');
        return;
    end
    if exist(model_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['Model file does not exist: ' model_path], model_path, '');
        return;
    end
    if same_path(arxml_path, model_path) || same_path(backup_path, model_path)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1031', 'error', ...
            'The backup path must differ from the model path.', backup_path, '');
        return;
    end
    model_dir = fileparts(model_path);
    if isempty(model_dir)
        model_dir = pwd;
    end
    old_dir = pwd;
    cleanup = onCleanup(@() cd(old_dir));
    cd(model_dir);
    try
        model_handle = load_system(model_path);
        model_name = char(get_param(model_handle, 'Name'));
    catch err
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1021', 'error', ...
            ['Could not load model: ' getReport(err, 'basic')], model_path, '');
        return;
    end
    snapshot_before = read_model_snapshot(model_name, model_path);
    component_path = '';
    if isfield(snapshot_before, 'component_path')
        component_path = char(snapshot_before.component_path);
    end
    current_token = preview_token(arxml_path, model_path, component_path);
    if ~strcmp(current_token, preview_token_value)
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1032', 'error', ...
            'The model or ARXML changed since the preview; run PreviewUpdate again.', ...
            model_path, 'Re-run PreviewUpdate and apply with the new token.');
        return;
    end
    backup_dir = fileparts(backup_path);
    if ~isempty(backup_dir) && exist(backup_dir, 'dir') ~= 7
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1033', 'error', ...
            ['Backup directory does not exist: ' backup_dir], backup_path, '');
        return;
    end
    try
        [copied, copy_message] = copyfile(model_path, backup_path);
    catch err
        copied = false;
        copy_message = getReport(err, 'basic');
    end
    if ~copied
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1034', 'error', ...
            ['Could not write the model backup: ' char(string(copy_message))], ...
            backup_path, 'Check permissions and free disk space.');
        return;
    end
    effective_arxml_path = optional_field(command, 'effective_arxml_path');
    if isempty(effective_arxml_path)
        effective_arxml_path = arxml_path;
    end
    if exist(effective_arxml_path, 'file') == 0
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1003', 'error', ...
            ['Effective ARXML file does not exist: ' effective_arxml_path], effective_arxml_path, '');
        return;
    end
    try
        imp = arxml.importer(effective_arxml_path);
        updateModel(imp, model_name, 'OpenReport', 'off');
        save_system(model_name, model_path);
        dictionary_path = '';
        try
            dictionary_path = char(get_param(model_name, 'DataDictionary'));
        catch
        end
        if ~isempty(dictionary_path)
            if exist(dictionary_path, 'file') == 0
                dictionary_path = fullfile(model_dir, dictionary_path);
            end
            [dictionary_ok, dictionary_message] = save_dictionary(dictionary_path);
            if ~dictionary_ok
                error('roxy:bridge:dictionary', '%s', dictionary_message);
            end
        end
    catch err
        detail = getReport(err, 'basic');
        try
            close_system(model_name, 0);
        catch
        end
        try
            copyfile(backup_path, model_path);
        catch
        end
        response.status = 'failed';
        response.diagnostics{end+1} = make_diag('RXB-1035', 'error', ...
            ['updateModel failed; the original model was restored from backup: ' detail], ...
            model_path, 'Inspect the ARXML, model mapping and update report.');
        return;
    end
    snapshot_after = read_model_snapshot(model_name, model_path);
    payload = struct();
    payload.model_state_before = snapshot_before;
    payload.model_state_after = snapshot_after;
    payload.backup_path = char(backup_path);
    payload.model_path = char(model_path);
    payload.updated = true;
    response.payload = payload;
    if has_validation_errors(snapshot_after)
        response.status = 'needs_review';
        response.diagnostics{end+1} = make_diag('RXB-2002', 'warning', ...
            'The updated model has AUTOSAR validation findings.', model_path, ...
            'Review the validation entries in the payload.');
    else
        response.status = 'ok';
    end
    close_system(model_name, 0);
end

function snapshot = read_model_snapshot(model_name, model_path)
    snapshot = struct();
    snapshot.model = char(model_name);
    snapshot.model_path = char(model_path);
    snapshot.component_path = '';
    snapshot.ports = {};
    snapshot.runnables = {};
    snapshot.events = {};
    snapshot.data_accesses = {};
    snapshot.mappings = {};
    snapshot.validation = {};
    snapshot.parameter_accesses = {};
    snapshot.per_instance_memories = {};
    snapshot.service_needs = {};
    snapshot.irv_accesses = {};
    arProps = autosar.api.getAUTOSARProperties(model_name);
    candidate_list = find_paths(arProps, 'Component');
    composition_paths = find_paths(arProps, 'CompositionComponent');
    component_path = '';
    for i = 1:numel(candidate_list)
        candidate = char(candidate_list{i});
        if strcmp(last_segment(candidate), char(model_name))
            component_path = candidate;
            break;
        end
    end
    if isempty(component_path)
        for i = 1:numel(composition_paths)
            if strcmp(last_segment(composition_paths{i}), char(model_name))
                component_path = composition_paths{i};
                break;
            end
        end
    end
    if isempty(component_path) && ~isempty(candidate_list)
        component_path = candidate_list{1};
    end
    snapshot.component_path = component_path;
    if isempty(component_path)
        return;
    end
    prefix = [component_path '/'];
    is_composition = ismember(component_path, composition_paths);
    if is_composition
        comp = struct();
        comp.name = last_segment(component_path);
        comp.path = component_path;
        comp.prototypes = {};
        prototypes = find_paths(arProps, 'ComponentPrototype');
        for i = 1:numel(prototypes)
            proto_path = prototypes{i};
            if ~starts_with(proto_path, prefix)
                continue;
            end
            item = struct('name', last_segment(proto_path), 'path', proto_path, 'type_name', '');
            try
                value = get(arProps, proto_path, 'Type');
                if ~isempty(value)
                    item.type_name = char(string(value));
                end
            catch
            end
            comp.prototypes{end+1} = item;
        end
        comp.connectors = {};
        assembly_connectors = find_paths(arProps, 'AssemblyConnector');
        delegation_connectors = find_paths(arProps, 'DelegationConnector');
        all_connectors = find_paths(arProps, 'Connector');
        for i = 1:numel(all_connectors)
            conn_path = all_connectors{i};
            if ~starts_with(conn_path, prefix)
                continue;
            end
            if ismember(conn_path, delegation_connectors)
                kind = 'Delegation';
            elseif ismember(conn_path, assembly_connectors)
                kind = 'Assembly';
            else
                kind = 'Other';
            end
            comp.connectors{end+1} = struct('name', last_segment(conn_path), ...
                'path', conn_path, 'kind', kind);
        end
        comp.deployments = {};
        mappings = find_paths(arProps, 'SwcToEcuMapping');
        for i = 1:numel(mappings)
            map_path = mappings{i};
            item = struct('name', last_segment(map_path), 'path', map_path, ...
                'ecu', '', 'components', {{}});
            try
                value = get(arProps, map_path, 'EcuInstance');
                if ~isempty(value)
                    item.ecu = char(string(value));
                end
            catch
            end
            try
                value = get(arProps, map_path, 'Component');
                item.components = to_string_cell(value);
            catch
            end
            comp.deployments{end+1} = item;
        end
        comp.system_mappings = {};
        system_mappings = find_paths(arProps, 'SystemMapping');
        for i = 1:numel(system_mappings)
            comp.system_mappings{end+1} = last_segment(system_mappings{i});
        end
        root_paths = find_paths(arProps, 'RootSwCompositionPrototype');
        comp.root = '';
        if ~isempty(root_paths)
            comp.root = root_paths{1};
        end
        snapshot.composition = comp;
    end
    collection_specs = { ...
        'ParameterAccess', 'parameter_accesses'; ...
        'PerInstanceMemory', 'per_instance_memories'; ...
        'ServiceDependency', 'service_needs'; ...
        'IrvAccess', 'irv_accesses' ...
    };
    for s = 1:size(collection_specs, 1)
        paths = find_paths(arProps, collection_specs{s, 1});
        field = collection_specs{s, 2};
        for i = 1:numel(paths)
            item_path = paths{i};
            if ~starts_with(item_path, prefix)
                continue;
            end
            item = struct('name', last_segment(item_path), 'path', item_path, ...
                'kind', collection_specs{s, 1});
            snapshot.(field){end+1} = item;
        end
    end
    provided_required = find_paths(arProps, 'ProvidedRequiredPort');
    provided = find_paths(arProps, 'ProvidedPort');
    required = find_paths(arProps, 'RequiredPort');
    ports = find_paths(arProps, 'Port');
    for i = 1:numel(ports)
        port_path = ports{i};
        if ~starts_with(port_path, prefix)
            continue;
        end
        item = struct();
        item.name = last_segment(port_path);
        item.path = port_path;
        if ismember(port_path, provided_required)
            item.direction = 'ProvideRequire';
        elseif ismember(port_path, provided)
            item.direction = 'Provide';
        elseif ismember(port_path, required)
            item.direction = 'Require';
        else
            item.direction = 'Unknown';
        end
        interface_name = '';
        try
            value = get(arProps, port_path, 'Interface');
            if ~isempty(value)
                interface_name = char(string(value));
            end
        catch
        end
        item.interface = interface_name;
        snapshot.ports{end+1} = item;
    end
    runnables = find_paths(arProps, 'Runnable');
    for i = 1:numel(runnables)
        runnable_path = runnables{i};
        if ~starts_with(runnable_path, prefix)
            continue;
        end
        item = struct();
        item.name = last_segment(runnable_path);
        item.path = runnable_path;
        item.symbol = '';
        item.can_be_invoked_concurrently = false;
        try
            value = get(arProps, runnable_path, 'symbol');
            if ~isempty(value)
                item.symbol = char(string(value));
            end
        catch
        end
        try
            item.can_be_invoked_concurrently = logical( ...
                get(arProps, runnable_path, 'canBeInvokedConcurrently'));
        catch
        end
        snapshot.runnables{end+1} = item;
    end
    init_events = find_paths(arProps, 'InitEvent');
    timing_events = find_paths(arProps, 'TimingEvent');
    data_events = find_paths(arProps, 'DataReceivedEvent');
    op_events = find_paths(arProps, 'OperationInvokedEvent');
    events = find_paths(arProps, 'Event');
    for i = 1:numel(events)
        event_path = events{i};
        if ~starts_with(event_path, prefix)
            continue;
        end
        item = struct();
        item.name = last_segment(event_path);
        item.path = event_path;
        if ismember(event_path, init_events)
            item.kind = 'Init';
        elseif ismember(event_path, timing_events)
            item.kind = 'Timing';
        elseif ismember(event_path, data_events)
            item.kind = 'DataReceived';
        elseif ismember(event_path, op_events)
            item.kind = 'OperationInvoked';
        else
            item.kind = 'Other';
        end
        item.start_on_event = '';
        try
            value = get(arProps, event_path, 'StartOnEvent');
            if ~isempty(value)
                item.start_on_event = last_segment(char(string(value)));
            end
        catch
        end
        item.period = 0;
        try
            value = get(arProps, event_path, 'Period');
            if ~isempty(value)
                item.period = double(value);
            end
        catch
        end
        item.trigger = '';
        try
            value = get(arProps, event_path, 'Trigger');
            if ~isempty(value)
                item.trigger = char(string(value));
            end
        catch
        end
        snapshot.events{end+1} = item;
    end
    accesses = find_paths(arProps, 'DataAccess');
    parameter_access_paths = find_paths(arProps, 'ParameterAccess');
    irv_access_paths = find_paths(arProps, 'IrvAccess');
    for i = 1:numel(accesses)
        access_path = accesses{i};
        if ~starts_with(access_path, prefix)
            continue;
        end
        if ismember(access_path, parameter_access_paths) || ismember(access_path, irv_access_paths)
            continue;
        end
        item = struct();
        item.name = last_segment(access_path);
        item.path = access_path;
        item.kind = '';
        try
            value = get(arProps, access_path, 'Kind');
            if ~isempty(value)
                item.kind = char(string(value));
            end
        catch
        end
        snapshot.data_accesses{end+1} = item;
    end
    slMap = autosar.api.getSimulinkMapping(model_name);
    inports = find_system(model_name, 'SearchDepth', 1, 'BlockType', 'Inport');
    for i = 1:numel(inports)
        port_name = char(get_param(inports{i}, 'Name'));
        try
            [ar_port, data_element, access_mode] = getInport(slMap, port_name);
            item = struct('simulink_port', port_name, 'ar_port', char(ar_port), ...
                'direction', 'Inport', 'data_element', char(data_element), ...
                'access_mode', char(access_mode));
            snapshot.mappings{end+1} = item;
        catch
        end
    end
    outports = find_system(model_name, 'SearchDepth', 1, 'BlockType', 'Outport');
    for i = 1:numel(outports)
        port_name = char(get_param(outports{i}, 'Name'));
        try
            [ar_port, data_element, access_mode] = getOutport(slMap, port_name);
            item = struct('simulink_port', port_name, 'ar_port', char(ar_port), ...
                'direction', 'Outport', 'data_element', char(data_element), ...
                'access_mode', char(access_mode));
            snapshot.mappings{end+1} = item;
        catch
        end
    end
    try
        functions = slMap.find('Functions');
        if ~iscell(functions)
            functions = num2cell(functions);
        end
        for i = 1:numel(functions)
            function_name = char(functions{i});
            try
                runnable = char(getFunction(slMap, function_name));
                item = struct('simulink_port', function_name, 'ar_port', runnable, ...
                    'direction', 'Function', 'data_element', '', 'access_mode', '');
                snapshot.mappings{end+1} = item;
            catch
            end
        end
    catch
    end
    lastwarn('');
    if ~is_composition
        try
            captured = evalc('autosar.api.validateModel(model_name);');
            captured = strtrim(captured);
            if ~isempty(captured)
                entry = struct('severity', 'warning', 'message', captured);
                snapshot.validation{end+1} = entry;
            end
        catch err
            entry = struct('severity', 'error', ...
                'message', getReport(err, 'basic'));
            snapshot.validation{end+1} = entry;
        end
        [warning_message, warning_id] = lastwarn();
        if ~isempty(warning_message)
            entry = struct('severity', 'warning', ...
                'message', [warning_message ' [' warning_id ']']);
            snapshot.validation{end+1} = entry;
        end
    end
end

function list = to_string_cell(value)
    if ischar(value)
        list = {value};
    elseif isstring(value)
        list = cellstr(value(:));
    elseif iscell(value)
        list = cellfun(@(item) char(string(item)), value, 'UniformOutput', false);
    else
        list = {};
    end
end

function paths = find_paths(arProps, category)
    try
        result = find(arProps, '', category, 'PathType', 'FullyQualified');
    catch
        result = {};
    end
    if isempty(result)
        paths = {};
        return;
    end
    if ischar(result)
        paths = {result};
        return;
    end
    if isstring(result)
        paths = cellstr(result);
        return;
    end
    if iscell(result)
        paths = cellfun(@(value) char(string(value)), result, 'UniformOutput', false);
        return;
    end
    paths = {};
end

function [selected, ok, message] = select_component(names, requested, model_path)
    selected = '';
    ok = false;
    message = '';
    if iscell(names)
        list = names;
    else
        list = {names};
    end
    list = cellfun(@(value) char(string(value)), list, 'UniformOutput', false);
    if ~isempty(requested)
        requested = char(requested);
        for i = 1:numel(list)
            if strcmp(list{i}, requested) || strcmp(last_segment(list{i}), requested)
                selected = list{i};
                ok = true;
                return;
            end
        end
        message = ['Component "' requested '" was not found in the ARXML file.'];
        return;
    end
    [~, model_stem] = fileparts(char(model_path));
    for i = 1:numel(list)
        if strcmp(last_segment(list{i}), model_stem)
            selected = list{i};
            ok = true;
            return;
        end
    end
    if numel(list) == 1
        selected = list{1};
        ok = true;
        return;
    end
    message = ['The ARXML file contains multiple components (' ...
        strjoin(list, ', ') '); specify component explicitly.'];
end

function env = probe_environment()
    env = struct();
    env.matlab_version = version();
    release = version('-release');
    if isempty(release)
        release = '';
    elseif release(1) ~= 'R'
        release = ['R' release];
    end
    env.matlab_release = release;
    env.platform = computer('arch');
    env.autosar_blockset = logical(license('test', 'AUTOSAR_Blockset') == 1);
    env.simulink = logical(license('test', 'Simulink') == 1);
    env.license_ok = env.autosar_blockset && env.simulink;
    capabilities = {};
    try
        if exist('arxml.importer', 'class') == 8
            capabilities{end+1} = 'arxml.importer';
            methods_to_check = {'createComponentAsModel', 'createCompositionAsModel', ...
                'updateModel', 'updateAUTOSARProperties'};
            for i = 1:numel(methods_to_check)
                try
                    if ismethod('arxml.importer', methods_to_check{i})
                        capabilities{end+1} = methods_to_check{i};
                    end
                catch
                end
            end
        end
    catch
    end
    api_names = {'autosar.api.getAUTOSARProperties', 'autosar.api.getSimulinkMapping', ...
        'autosar.api.validateModel'};
    for i = 1:numel(api_names)
        try
            if exist(api_names{i}, 'class') == 8 || ~isempty(which(api_names{i}))
                capabilities{end+1} = api_names{i};
            end
        catch
        end
    end
    env.capabilities = capabilities;
end

function [ok, message] = environment_ready(env)
    ok = false;
    if ~env.simulink
        message = 'Simulink is not available or has no usable license.';
        return;
    end
    if ~env.autosar_blockset
        message = 'AUTOSAR Blockset is not installed or has no usable license.';
        return;
    end
    if ~env.license_ok
        message = 'Simulink or AUTOSAR Blockset license is not available.';
        return;
    end
    if exist('arxml.importer', 'class') ~= 8
        message = 'The arxml.importer class is not available.';
        return;
    end
    ok = true;
    message = '';
end

function token = preview_token(arxml_path, model_path, component_path)
    token = sha256_text([sha256_file(arxml_path) '|' sha256_file(model_path) '|' char(component_path)]);
end

function digest = sha256_file(path)
    fid = fopen(path, 'rb');
    if fid < 0
        error('roxy:bridge:hash', 'Could not open file for hashing: %s', path);
    end
    cleanup = onCleanup(@() fclose(fid));
    bytes = fread(fid, Inf, '*uint8');
    digest = sha256_bytes(bytes);
end

function digest = sha256_text(text)
    digest = sha256_bytes(uint8(unicode2native(char(text), 'UTF-8')));
end

function digest = sha256_bytes(bytes)
    md = java.security.MessageDigest.getInstance('SHA-256');
    md.update(bytes);
    hash = typecast(md.digest(), 'uint8');
    digest = lower(reshape(dec2hex(hash, 2).', 1, []));
end

function [ok, message] = save_dictionary(path)
    ok = false;
    message = '';
    try
        dictionary = Simulink.data.dictionary.open(path);
        saveChanges(dictionary);
        close(dictionary);
        ok = true;
    catch err
        message = getReport(err, 'basic');
    end
end

function same = same_path(a, b)
    a = char(a);
    b = char(b);
    same = strcmpi(strrep(a, '\', '/'), strrep(b, '\', '/'));
end

function name = last_segment(path)
    parts = strsplit(strrep(char(path), '\', '/'), '/');
    parts = parts(~cellfun(@isempty, parts));
    if isempty(parts)
        name = '';
    else
        name = parts{end};
    end
end

function result = starts_with(text, prefix)
    text = char(text);
    prefix = char(prefix);
    result = numel(text) >= numel(prefix) && strcmp(text(1:numel(prefix)), prefix);
end

function value = optional_field(command, field)
    value = '';
    if isfield(command, field)
        raw = command.(field);
        if ~isempty(raw)
            value = char(string(raw));
        end
    end
end

function value = require_field(command, field)
    value = optional_field(command, field);
end

function result = has_validation_errors(snapshot)
    result = false;
    if ~isfield(snapshot, 'validation')
        return;
    end
    entries = snapshot.validation;
    for i = 1:numel(entries)
        if isfield(entries{i}, 'severity') && strcmp(entries{i}.severity, 'error')
            result = true;
            return;
        end
    end
end

function item = make_diag(code, severity, message, object_path, suggestion)
    item = struct();
    item.code = char(code);
    item.severity = char(severity);
    item.message = char(message);
    if nargin >= 4 && ~isempty(object_path)
        item.object_path = char(object_path);
    end
    if nargin >= 5 && ~isempty(suggestion)
        item.suggestion = char(suggestion);
    end
end

function write_response(response_file, response)
    if isfield(response, 'environment') && isempty(response.environment)
        response = rmfield(response, 'environment');
    end
    if isfield(response, 'payload') && isempty(response.payload)
        response = rmfield(response, 'payload');
    end
    if ~isfield(response, 'diagnostics') || isempty(response.diagnostics)
        response.diagnostics = {};
    end
    text = jsonencode(response, 'PrettyPrint', true);
    fid = fopen(response_file, 'w');
    if fid < 0
        error('roxy:bridge:write', 'Could not write response file: %s', response_file);
    end
    cleanup = onCleanup(@() fclose(fid));
    fwrite(fid, text, 'char');
end
