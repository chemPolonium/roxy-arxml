% Import samples/structured-interface.arxml into an AUTOSAR Classic data
% dictionary and check that MATLAB keeps the array and record shapes.
%
% Usage, from the repository root:
%   matlab -batch "run('docs/acceptance-structured-types.m')"
%
% A passing run prints OK and exits 0. The dictionary lives in the system
% temp folder and is rewritten on every run.

here = fileparts(mfilename('fullpath'));
fixture = fullfile(here, '..', 'samples', 'structured-interface.arxml');

% Keep the dictionary, its backups and the update report out of the repo.
work = tempname;
mkdir(work);
previous = cd(work);
restore = onCleanup(@() cd(previous));
dictionary = fullfile(work, 'roxy_structured_types.sldd');

dd = Simulink.data.dictionary.create(dictionary);
data = Simulink.dictionary.archdata.open(dictionary);
data.addPlatformMapping('AUTOSARClassic');
data.save();
data.close();

importer = arxml.importer(fixture);
importer.updateArchitecturalData(dictionary, ...
    'UseValueTypes', true, 'OpenReport', 'off');

data = Simulink.dictionary.archdata.open(dictionary);
interfaces = data.getInterfaceNames();
assert(any(strcmp(interfaces, 'ArrayInterface')), 'ArrayInterface is missing');
assert(any(strcmp(interfaces, 'RecordInterface')), 'RecordInterface is missing');

array = data.getDataType('ByteArray4');
assert(isa(array, 'Simulink.dictionary.archdata.ValueType'), ...
    'ByteArray4 did not import as a ValueType');
assert(strcmp(array.DataType, 'ByteIdt'), ...
    'ByteArray4 should keep the ByteIdt element type');
assert(strcmp(array.Dimensions, '[4 1]'), ...
    'ByteArray4 should keep four elements');

record = data.getDataType('SpeedRecord');
assert(isa(record, 'Simulink.dictionary.archdata.ValueType'), ...
    'SpeedRecord did not import as a ValueType');
assert(contains(record.DataType, 'SpeedRecordIdt'), ...
    'SpeedRecord should keep the SpeedRecordIdt structure');

array_type = array.DataType;
array_dimensions = array.Dimensions;
record_type = record.DataType;
record_dimensions = record.Dimensions;
data.save();
data.close();
fprintf('OK: array = %s %s, record = %s %s\n', ...
    array_type, array_dimensions, record_type, record_dimensions);
