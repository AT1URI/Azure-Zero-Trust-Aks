{{- define "zero-trust-api.name" -}}
{{- default .Chart.Name .Values.nameOverride | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "zero-trust-api.fullname" -}}
{{- printf "%s" .Release.Name | trunc 63 | trimSuffix "-" -}}
{{- end -}}

{{- define "zero-trust-api.labels" -}}
app.kubernetes.io/name: {{ include "zero-trust-api.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
{{- end -}}

{{- define "zero-trust-api.selectorLabels" -}}
app.kubernetes.io/name: {{ include "zero-trust-api.name" . }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}
